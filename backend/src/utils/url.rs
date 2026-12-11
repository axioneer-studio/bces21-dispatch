//! Encodage d'URL identique à `urllib.parse.urlencode` de Python.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

/// Caractères laissés tels quels par `quote_plus` (en plus des lettres et chiffres).
const QUOTE_PLUS: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'_')
    .remove(b'.')
    .remove(b'-')
    .remove(b'~')
    .remove(b' ');

/// Caractères laissés tels quels par `quote` (en plus des lettres et chiffres).
const QUOTE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'_')
    .remove(b'.')
    .remove(b'-')
    .remove(b'~')
    .remove(b'/');

/// `quote` : tout en `%XX` sauf lettres, chiffres et `_.-~/`.
pub fn quote(value: &str) -> String {
    utf8_percent_encode(value, QUOTE).to_string()
}

/// `Content-Disposition` d'un fichier : nom ASCII (caractères non ASCII en
/// `?`, guillemets en apostrophes) et nom UTF-8 encodé.
pub fn content_disposition(disposition: &str, name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii() {
                if c == '"' { '\'' } else { c }
            } else {
                '?'
            }
        })
        .collect();
    format!(
        "{disposition}; filename=\"{ascii}\"; filename*=UTF-8''{}",
        quote(name)
    )
}

/// `quote_plus` : espaces en `+`, le reste en `%XX`.
pub fn quote_plus(value: &str) -> String {
    utf8_percent_encode(value, QUOTE_PLUS)
        .to_string()
        .replace(' ', "+")
}

/// `urlencode` d'une liste de paires (les valeurs absentes sont omises).
pub fn urlencode<'a>(pairs: impl IntoIterator<Item = (&'a str, Option<&'a str>)>) -> String {
    pairs
        .into_iter()
        .filter_map(|(key, value)| {
            value.map(|value| format!("{}={}", quote_plus(key), quote_plus(value)))
        })
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_python_urlencode() {
        assert_eq!(quote_plus("identify guilds"), "identify+guilds");
        assert_eq!(
            quote_plus("http://localhost:8000/a?b=c"),
            "http%3A%2F%2Flocalhost%3A8000%2Fa%3Fb%3Dc"
        );
        assert_eq!(quote_plus("Session expirée"), "Session+expir%C3%A9e");
        assert_eq!(
            urlencode([("error", Some("x")), ("skip", None), ("d", Some("a b"))]),
            "error=x&d=a+b"
        );
    }
}
