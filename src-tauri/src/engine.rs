//! Noctorium Tauri is a front-end. Noctorium -- the desktop app, which is the engine: every service, sign-in, the
//! queue, the player -- opens it from Settings › Front end and hands it the address of the player's page it serves on
//! this computer, with its key, in NOCTORIUM_ADDRESS.
//!
//! Opened on its own, it is a remote control: it asks for the address another computer's Noctorium shows under
//! Settings › Control from a browser, and shows that player's page.

use tauri::Url;

/// What the window says when NOCTORIUM_ADDRESS is not an address on this computer.
pub const NOT_FROM_NOCTORIUM: &str = "Open this front end from Noctorium: Settings › Front end.";

/// What the remote's entry screen says when what was typed is not such an address.
pub const NOT_AN_ADDRESS: &str =
    "That is not a Noctorium address. Copy it from Settings › Control from a browser on the computer you want to control: it starts with http:// and ends with its key.";

/// Where Noctorium's page is: [given] (NOCTORIUM_ADDRESS), and only one on this computer, the only kind it hands out.
pub fn address(given: Option<String>) -> Result<String, String> {
    let given = given.unwrap_or_default().trim().to_string();
    let local = ["http://127.0.0.1:", "http://localhost:", "http://[::1]:"].iter().any(|start| {
        // The port, and nothing else, up to the path: "http://127.0.0.1:80@elsewhere/" is not this computer.
        given.strip_prefix(start).is_some_and(|rest| {
            let port = rest.split(['/', '?']).next().unwrap_or("");
            !port.is_empty() && port.chars().all(|c| c.is_ascii_digit())
        })
    });
    if local { Ok(given) } else { Err(NOT_FROM_NOCTORIUM.to_string()) }
}

/// Another computer's Noctorium, from the address its Control from a browser shows: plain http to a host and port,
/// no name or password before the host, carrying its key. Gives the address to open and the host:port the window
/// may stay on.
pub fn remote(entered: &str) -> Result<(Url, String), String> {
    let url = Url::parse(entered.trim()).map_err(|_| NOT_AN_ADDRESS.to_string())?;
    let keyed = url.query_pairs().any(|(name, value)| name == "key" && !value.is_empty());
    let host = url.host_str().filter(|host| !host.is_empty());
    match (url.scheme(), host, url.username().is_empty() && url.password().is_none(), keyed) {
        ("http", Some(host), true, true) => {
            let place = format!("{host}:{}", url.port_or_known_default().unwrap_or(80));
            Ok((url, place))
        }
        _ => Err(NOT_AN_ADDRESS.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_the_one_noctorium_hands_over() {
        assert_eq!(address(Some("http://127.0.0.1:7320/?key=abc".into())).unwrap(), "http://127.0.0.1:7320/?key=abc");
    }

    #[test]
    fn opened_any_other_way_it_says_where_to_open_it_from() {
        for given in [None, Some(""), Some("nonsense"), Some("http://192.168.1.4:7320/?key=abc"), Some("https://example.com/"), Some("http://127.0.0.1:80@example.com/")] {
            assert_eq!(address(given.map(Into::into)).unwrap_err(), NOT_FROM_NOCTORIUM);
        }
    }

    #[test]
    fn a_remote_is_the_address_another_noctorium_shows() {
        let (url, place) = remote("  http://192.168.1.4:7320/?key=abc ").unwrap();
        assert_eq!(url.as_str(), "http://192.168.1.4:7320/?key=abc");
        assert_eq!(place, "192.168.1.4:7320");
    }

    #[test]
    fn a_remote_without_its_key_or_with_a_name_before_the_host_is_refused() {
        for entered in ["", "192.168.1.4:7320", "http://192.168.1.4:7320/", "http://192.168.1.4:7320/?key=", "https://example.com/?key=abc", "http://me:pw@192.168.1.4:7320/?key=abc", "file:///c:/x?key=abc"] {
            assert_eq!(remote(entered).unwrap_err(), NOT_AN_ADDRESS, "{entered}");
        }
    }
}
