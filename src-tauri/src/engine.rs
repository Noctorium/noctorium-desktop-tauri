//! Noctorium's Kotlin engine -- the Noctorium CLI's `noctorium web --shell` -- found, started and stopped.
//!
//! The engine is the whole player: every service, sign-in, the queue, downloads, Connect, the equaliser, the account.
//! It serves the full player's page on this computer only, behind a key, and the window shows that page.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// The address, with its key, from the engine's ready line; None for any other line.
pub fn ready_address(line: &str) -> Option<&str> {
    let address = line.trim().strip_prefix("NOCTORIUM_READY ")?;
    address.starts_with("http://127.0.0.1:").then_some(address)
}

/// The engine's launcher, first found wins: NOCTORIUM_CLI, named outright; the engine packaged with this app, in
/// [resources]; a Noctorium CLI installed on this computer, as `noctorium` on the PATH.
pub fn find(resources: Option<&Path>, named: Option<PathBuf>) -> PathBuf {
    if let Some(named) = named {
        return named;
    }
    let launcher: &[&str] = if cfg!(windows) { &["noctorium.exe"] } else { &["bin", "noctorium"] };
    if let Some(resources) = resources {
        let packaged = launcher.iter().fold(resources.join("engine"), |path, part| path.join(part));
        if packaged.exists() {
            return packaged;
        }
    }
    PathBuf::from(if cfg!(windows) { "noctorium.exe" } else { "noctorium" })
}

/// A port nothing is listening on, from the system.
fn free_port() -> std::io::Result<u16> {
    Ok(std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

/// The engine, running.
pub struct Engine {
    pub address: String,
    child: Child,
}

impl Engine {
    /// Starts the engine at [launcher] and waits, up to [timeout], for it to say where it is.
    pub fn start(launcher: &Path, timeout: Duration) -> Result<Engine, String> {
        let port = free_port().map_err(|e| format!("No port for Noctorium's engine: {e}"))?;
        let batch = launcher.extension().is_some_and(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd"));
        let mut command = if batch {
            let mut c = Command::new("cmd");
            c.arg("/c").arg(launcher);
            c
        } else {
            Command::new(launcher)
        };
        command.args(["web", "--shell", "--port", &port.to_string()]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console behind the window
        }
        let mut child = command.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "Noctorium's engine was not found. Install the Noctorium CLI, or set NOCTORIUM_CLI to its launcher.".to_string()
            } else {
                format!("Noctorium's engine could not start: {e}")
            }
        })?;

        // Both streams are read to the end, so the engine never blocks on a full pipe; the ready line is passed on.
        let (lines, heard) = mpsc::channel::<String>();
        for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>)]
            .into_iter()
            .flatten()
        {
            let lines = lines.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    let _ = lines.send(line);
                }
            });
        }
        drop(lines);

        let mut said: Vec<String> = Vec::new();
        let until = std::time::Instant::now() + timeout;
        loop {
            let left = until.saturating_duration_since(std::time::Instant::now());
            match heard.recv_timeout(left) {
                Ok(line) => {
                    if let Some(address) = ready_address(&line) {
                        let address = address.to_string();
                        // The rest of what it says is read and dropped, so its pipes stay open and empty.
                        std::thread::spawn(move || for _ in heard {});
                        return Ok(Engine { address, child });
                    }
                    said.push(line);
                    if said.len() > 20 {
                        said.remove(0);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    let code = child.wait().ok().and_then(|s| s.code()).map_or("?".into(), |c| c.to_string());
                    return Err(format!("Noctorium's engine stopped before it was ready (exit {code}).\n{}", said.join("\n")));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let _ = child.kill();
                    return Err(format!("Noctorium's engine said nothing for {} seconds.", timeout.as_secs()));
                }
            }
        }
    }

    /// Stops the engine: its stdin closing is its signal, and it is killed if it has not gone in [grace].
    pub fn stop(mut self, grace: Duration) {
        drop(self.child.stdin.take());
        let until = std::time::Instant::now() + grace;
        while std::time::Instant::now() < until {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// Whether the engine has stopped by itself.
    pub fn stopped(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ready_line_gives_the_address_and_nothing_else_is_taken_for_one() {
        assert_eq!(ready_address("NOCTORIUM_READY http://127.0.0.1:7391/?key=abc\r"), Some("http://127.0.0.1:7391/?key=abc"));
        assert_eq!(ready_address("NOCTORIUM_READY http://192.168.1.4:7391/?key=abc"), None);
        assert_eq!(ready_address("starting"), None);
    }

    #[test]
    fn the_engine_is_the_named_one_then_the_packaged_one_then_the_installed_one() {
        assert_eq!(find(None, Some("/x/noctorium".into())), PathBuf::from("/x/noctorium"));
        let folder = std::env::temp_dir().join(format!("noctorium-tauri-find-{}", std::process::id()));
        let launcher = if cfg!(windows) { folder.join("engine").join("noctorium.exe") } else { folder.join("engine").join("bin").join("noctorium") };
        std::fs::create_dir_all(launcher.parent().unwrap()).unwrap();
        std::fs::write(&launcher, "").unwrap();
        assert_eq!(find(Some(&folder), None), launcher);
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(find(Some(&folder), None).ends_with(if cfg!(windows) { "noctorium.exe" } else { "noctorium" }));
    }

    /// A stand-in engine: a script that prints the ready line and waits for its stdin to close.
    fn fake(body: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("noctorium-tauri-fake-{}-{}", std::process::id(), body.len()));
        std::fs::create_dir_all(&folder).unwrap();
        if cfg!(windows) {
            let launcher = folder.join("noctorium.cmd");
            std::fs::write(&launcher, format!("@echo off\r\n{body}\r\n")).unwrap();
            launcher
        } else {
            let launcher = folder.join("noctorium");
            std::fs::write(&launcher, format!("#!/bin/sh\n{body}\n")).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            launcher
        }
    }

    #[test]
    fn the_engine_is_started_its_address_read_and_it_stops_when_told() {
        let launcher = if cfg!(windows) {
            fake("echo starting\r\necho NOCTORIUM_READY http://127.0.0.1:%4/?key=k\r\nmore > nul")
        } else {
            fake("echo starting\necho \"NOCTORIUM_READY http://127.0.0.1:$4/?key=k\"\ncat > /dev/null")
        };
        let engine = Engine::start(&launcher, Duration::from_secs(20)).unwrap();
        assert!(engine.address.starts_with("http://127.0.0.1:") && engine.address.ends_with("/?key=k"), "{}", engine.address);
        engine.stop(Duration::from_secs(5));
    }

    #[test]
    fn an_engine_that_stops_before_it_is_ready_says_so() {
        let launcher = if cfg!(windows) { fake("echo no Java here\r\nexit /b 3") } else { fake("echo no Java here\nexit 3") };
        let error = Engine::start(&launcher, Duration::from_secs(20)).err().unwrap();
        assert!(error.contains("stopped before it was ready") && error.contains("no Java here"), "{error}");
    }
}
