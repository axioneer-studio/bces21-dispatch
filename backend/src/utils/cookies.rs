//! En-têtes `Set-Cookie` au format de Starlette (`set_cookie` / `delete_cookie`).

use chrono::{DateTime, Utc};

use crate::config::Config;

/// Expiration d'un cookie.
pub enum CookieLife {
    Until(DateTime<Utc>),
    MaxAge(i64),
    /// Suppression (`expires` en 1970 et `Max-Age=0`).
    Delete,
}

/// Cookie HttpOnly, SameSite=Lax, chemin `/`, sur le domaine de session.
pub fn set_cookie(config: &Config, name: &str, value: &str, life: CookieLife) -> String {
    let mut parts = vec![format!(
        "{name}={}",
        if matches!(life, CookieLife::Delete) {
            "\"\""
        } else {
            value
        }
    )];
    if let Some(domain) = config
        .session_cookie_domain
        .as_deref()
        .filter(|d| !d.is_empty())
    {
        parts.push(format!("Domain={domain}"));
    }
    match life {
        CookieLife::Until(expires) => parts.push(format!(
            "expires={}",
            expires.format("%a, %d %b %Y %H:%M:%S GMT")
        )),
        CookieLife::MaxAge(seconds) => parts.push(format!("Max-Age={seconds}")),
        CookieLife::Delete => {
            parts.push("expires=Thu, 01 Jan 1970 00:00:00 GMT".into());
            parts.push("Max-Age=0".into());
        }
    }
    parts.push("HttpOnly".into());
    parts.push("Path=/".into());
    parts.push("SameSite=lax".into());
    if config.session_cookie_secure {
        parts.push("Secure".into());
    }
    parts.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn formats_like_starlette() {
        let mut config = Config::for_tests();
        config.session_cookie_domain = Some("example.com".into());
        config.session_cookie_secure = true;
        let expires = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        assert_eq!(
            set_cookie(&config, "s", "v", CookieLife::Until(expires)),
            "s=v; Domain=example.com; expires=Thu, 01 Jan 2026 00:00:00 GMT; HttpOnly; Path=/; SameSite=lax; Secure"
        );
        assert!(set_cookie(&config, "s", "v", CookieLife::Delete).contains("Max-Age=0"));
    }
}
