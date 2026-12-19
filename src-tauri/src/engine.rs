//! Noctorium Tauri is a front-end. Noctorium -- the desktop app, which is the engine: every service, sign-in, the
//! queue, the player -- opens it from Settings › Front end and hands it the address of the player's page it serves on
//! this computer, with its key, in NOCTORIUM_ADDRESS.

/// What the window says when it was not opened by Noctorium.
pub const NOT_FROM_NOCTORIUM: &str = "Open this front end from Noctorium: Settings › Front end.";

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
}