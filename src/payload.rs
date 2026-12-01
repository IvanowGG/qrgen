//! Building the text that goes into a QR code: plain text, URLs, Wi-Fi logins and vCards.

use clap::ValueEnum;
use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum PayloadError {
    #[error("empty {0}")]
    Empty(&'static str),
    #[error("invalid URL '{0}' (expected something like example.com/path)")]
    BadUrl(String),
    #[error("a password is required for {0} networks (use --security nopass for open networks)")]
    MissingPassword(&'static str),
    #[error("a vCard needs at least a name")]
    MissingName,
}

/// Wi-Fi security types understood by phone cameras.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Security {
    #[default]
    Wpa,
    Wep,
    Nopass,
}

impl Security {
    fn code(self) -> &'static str {
        match self {
            Security::Wpa => "WPA",
            Security::Wep => "WEP",
            Security::Nopass => "nopass",
        }
    }
}

pub fn text(s: &str) -> Result<String, PayloadError> {
    if s.is_empty() {
        return Err(PayloadError::Empty("text"));
    }
    Ok(s.to_string())
}

/// Adds `https://` when no scheme is given and checks the URL has a plausible host.
pub fn url(s: &str) -> Result<String, PayloadError> {
    let s = s.trim();
    if s.is_empty() {
        return Err(PayloadError::Empty("URL"));
    }
    let full = if s.contains("://") || s.starts_with("mailto:") || s.starts_with("tel:") {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    if let Some((scheme, rest)) = full.split_once("://") {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let valid_scheme = !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        let valid_host = !host.is_empty() && !host.contains(char::is_whitespace);
        if !valid_scheme || !valid_host || full.contains(char::is_whitespace) {
            return Err(PayloadError::BadUrl(s.to_string()));
        }
    }
    Ok(full)
}

/// Escapes `\ ; , : "` as required by the Wi-Fi QR format.
fn wifi_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | ';' | ',' | ':' | '"') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `WIFI:T:WPA;S:<ssid>;P:<password>;H:true;;`
pub fn wifi(
    ssid: &str,
    password: Option<&str>,
    security: Security,
    hidden: bool,
) -> Result<String, PayloadError> {
    if ssid.is_empty() {
        return Err(PayloadError::Empty("SSID"));
    }
    let mut out = format!("WIFI:T:{};S:{};", security.code(), wifi_escape(ssid));
    match (security, password.filter(|p| !p.is_empty())) {
        (Security::Nopass, _) => {}
        (s, None) => return Err(PayloadError::MissingPassword(s.code())),
        (_, Some(p)) => out.push_str(&format!("P:{};", wifi_escape(p))),
    }
    if hidden {
        out.push_str("H:true;");
    }
    out.push(';');
    Ok(out)
}

/// Contact fields for a vCard 3.0.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Contact {
    pub name: String,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub org: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

fn vcard_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\n', "\\n")
}

/// (property, value, wrapper applied to the escaped value)
type VcardField<'a> = (&'a str, &'a Option<String>, fn(String) -> String);

pub fn vcard(c: &Contact) -> Result<String, PayloadError> {
    let name = c.name.trim();
    if name.is_empty() {
        return Err(PayloadError::MissingName);
    }
    // N: Family;Given — split on the last space ("Ada Lovelace" -> Lovelace;Ada).
    let (given, family) = match name.rsplit_once(' ') {
        Some((g, f)) => (g, f),
        None => (name, ""),
    };
    let mut lines = vec![
        "BEGIN:VCARD".to_string(),
        "VERSION:3.0".to_string(),
        format!("N:{};{};;;", vcard_escape(family), vcard_escape(given)),
        format!("FN:{}", vcard_escape(name)),
    ];
    // (property, value, wrapper) — ADR puts the free-form address into the street field.
    let fields: [VcardField; 7] = [
        ("ORG", &c.org, |v| v),
        ("TITLE", &c.title, |v| v),
        ("TEL;TYPE=CELL", &c.phone, |v| v),
        ("EMAIL", &c.email, |v| v),
        ("URL", &c.url, |v| v),
        ("ADR", &c.address, |v| format!(";;{v};;;;")),
        ("NOTE", &c.note, |v| v),
    ];
    for (key, value, wrap) in fields {
        if let Some(v) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            lines.push(format!("{key}:{}", wrap(vcard_escape(v))));
        }
    }
    lines.push("END:VCARD".to_string());
    Ok(lines.join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(
            url("example.com/a?b=1").unwrap(),
            "https://example.com/a?b=1"
        );
        assert_eq!(url("http://x.org").unwrap(), "http://x.org");
        assert_eq!(url("mailto:me@x.org").unwrap(), "mailto:me@x.org");
        assert!(url("").is_err());
        assert!(url("not a url").is_err());
        assert!(url("https:///path").is_err());
    }

    #[test]
    fn wifi_payloads() {
        assert_eq!(
            wifi("Home;Net", Some("p:ss\"w"), Security::Wpa, true).unwrap(),
            r#"WIFI:T:WPA;S:Home\;Net;P:p\:ss\"w;H:true;;"#
        );
        assert_eq!(
            wifi("Cafe", None, Security::Nopass, false).unwrap(),
            "WIFI:T:nopass;S:Cafe;;"
        );
        assert_eq!(
            wifi("x", None, Security::Wpa, false),
            Err(PayloadError::MissingPassword("WPA"))
        );
        assert!(wifi("", Some("p"), Security::Wpa, false).is_err());
    }

    #[test]
    fn vcards() {
        let c = Contact {
            name: "Ada King Lovelace".into(),
            phone: Some("+44 20 1234".into()),
            email: Some("ada@example.org".into()),
            org: Some("Analytical Engines, Ltd".into()),
            ..Default::default()
        };
        let v = vcard(&c).unwrap();
        assert!(v.starts_with(
            "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Lovelace;Ada King;;;\r\nFN:Ada King Lovelace"
        ));
        assert!(v.contains("ORG:Analytical Engines\\, Ltd"));
        assert!(v.contains("TEL;TYPE=CELL:+44 20 1234"));
        assert!(v.ends_with("END:VCARD"));
        assert_eq!(vcard(&Contact::default()), Err(PayloadError::MissingName));
    }

    #[test]
    fn text_payload() {
        assert_eq!(text("hi").unwrap(), "hi");
        assert!(text("").is_err());
    }
}
