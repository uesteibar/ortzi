//! A bot's HTML as a shell runs it: locked. It reaches nothing of the app and nothing of the
//! network until he allows a host, and its one door is a message channel for its size, for what
//! it asks the bot, for what was kept from it and for a link that he pressed. The shell gives the
//! page its own origin, serves it with [`LockedPage::policy`] as its `Content-Security-Policy`
//! header, and checks every message that comes through the door.

use serde::Deserialize;

/// How the chat looks, so that a widget looks part of it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WidgetTheme {
    pub foreground: String,
    pub muted_foreground: String,
    pub accent: String,
    pub border: String,
    pub card: String,
    /// The family of the app's font, as CSS names it.
    pub font: String,
    pub dark: bool,
}

/// The page to serve, and the header to serve it with.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct LockedPage {
    pub html: String,
    /// The value of the `Content-Security-Policy` header.
    pub policy: String,
    /// The value of the `Permissions-Policy` header: no device, no place, no payment.
    pub permissions: String,
}

const PRELUDE: &str = include_str!("locked_prelude.js");
/// What the page may never ask for.
const PERMISSIONS: &str = "camera=(), microphone=(), geolocation=(), payment=(), usb=(), \
    serial=(), bluetooth=(), hid=(), midi=(), display-capture=(), clipboard-read=(), \
    clipboard-write=(), fullscreen=(), web-share=(), publickey-credentials-get=(), screen-wake-lock=(), \
    xr-spatial-tracking=(), gyroscope=(), accelerometer=(), magnetometer=()";
/// The longest host that may be allowed.
const LONGEST_HOST: usize = 253;
/// Words of links that open a connection before anything asks for one.
const EARLY: [&str; 5] = [
    "preconnect",
    "dns-prefetch",
    "prefetch",
    "prerender",
    "preload",
];

/// The page of a widget or a page of a bot, locked. `allowed`: the hosts that he allowed for this
/// file: their `https` addresses may load. A host that is not one is left out.
#[uniffi::export]
pub fn locked_page(html: String, theme: WidgetTheme, allowed: Vec<String>) -> LockedPage {
    let hosts: Vec<&str> = allowed
        .iter()
        .map(String::as_str)
        .filter(|h| is_host(h))
        .collect();
    LockedPage {
        html: format!(
            "{}{}",
            prelude(&theme),
            without_shadow_roots(&without_early_links(&html))
        ),
        policy: policy(&hosts),
        permissions: PERMISSIONS.to_string(),
    }
}

/// Whether a host may be allowed: a name or an address with a port, nothing else.
#[uniffi::export]
pub fn is_host(host: &str) -> bool {
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !name.contains(':') => (name, Some(port)),
        _ => (host, None),
    };
    let port_ok =
        port.is_none_or(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()));
    let labels_ok = name.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    });
    !name.is_empty() && name.len() <= LONGEST_HOST && name.contains('.') && labels_ok && port_ok
}

fn policy(hosts: &[&str]) -> String {
    let web: String = hosts
        .iter()
        .map(|host| format!(" https://{host}"))
        .collect();
    let connect = if web.is_empty() {
        " 'none'".to_string()
    } else {
        web.clone()
    };
    format!(
        "default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval'{web}; \
        style-src 'unsafe-inline'{web}; img-src data: blob:{web}; font-src data:{web}; \
        media-src data: blob:{web}; connect-src{connect}; frame-src 'none'; child-src 'none'; \
        worker-src 'none'; object-src 'none'; manifest-src 'none'; base-uri 'none'; \
        form-action 'none'; sandbox allow-scripts"
    )
}

/// A value of the theme that can stand in CSS as it is: no quote, no bracket, no semicolon.
fn css(value: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || " #%.,()-_".contains(c);
    value.chars().filter(|c| safe(*c)).take(120).collect()
}

fn prelude(theme: &WidgetTheme) -> String {
    let scheme = if theme.dark { "dark" } else { "light" };
    format!(
        "<!-- Ortzi: the theme and the door of this page. -->\
        <meta http-equiv=\"X-DNS-Prefetch-Control\" content=\"off\">\
        <style>:root{{--foreground:{};--muted-foreground:{};--accent:{};--border:{};--card:{};\
        color-scheme:{scheme}}}html,body{{margin:0;padding:0;background:transparent;\
        color:var(--foreground);font-family:{}}}</style><script>{PRELUDE}</script>",
        css(&theme.foreground),
        css(&theme.muted_foreground),
        css(&theme.accent),
        css(&theme.border),
        css(&theme.card),
        css(&theme.font),
    )
}

/// The page without links that would open a connection while it is read, before its scripts
/// run and whatever the content policy says: their `rel` no longer says it.
fn without_early_links(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut from = 0;
    let mut at = 0;
    while let Some(found) = lower[at..].find("<link") {
        let start = at + found;
        let end = lower[start..]
            .find('>')
            .map_or(lower.len(), |end| start + end);
        let tag = &lower[start..end];
        if EARLY.iter().any(|word| tag.contains(word)) {
            out.push_str(&html[from..start]);
            out.push_str("<link rel=\"x-kept-back\"");
            from = end;
        }
        at = end.max(start + 1);
    }
    out.push_str(&html[from..]);
    out
}

/// The page without shadow roots that the parser would make: the head of the page watches for
/// frames in the document and in the shadow roots that scripts make, not in these.
fn without_shadow_roots(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut from = 0;
    for (at, _) in lower.match_indices("shadowroot") {
        out.push_str(&html[from..at]);
        out.push_str("data-kept-");
        from = at;
    }
    out.push_str(&html[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> WidgetTheme {
        WidgetTheme {
            foreground: "#1a1a1a".into(),
            muted_foreground: "rgb(90, 90, 90)".into(),
            accent: "#3b5bdb\"};</style><script>alert(1)</script>".into(),
            border: "#e5e5e5".into(),
            card: "#fff".into(),
            font: "Inter, system-ui, sans-serif".into(),
            dark: false,
        }
    }

    #[test]
    fn nothing_of_the_network_loads_until_a_host_is_allowed_and_then_only_over_https() {
        let page = locked_page("<h1>Hi</h1>".into(), theme(), Vec::new());
        assert!(page.policy.starts_with("default-src 'none';"));
        assert!(page.policy.contains("connect-src 'none';"));
        assert!(page.policy.contains("form-action 'none'"));
        assert!(page.policy.ends_with("sandbox allow-scripts"));
        assert!(!page.policy.contains("http:"));

        let allowed = vec![
            "cdn.jsdelivr.net".to_string(),
            "*".to_string(),
            "evil.com; script-src *".to_string(),
            "localhost".to_string(),
        ];
        let page = locked_page(String::new(), theme(), allowed);
        assert!(
            page.policy
                .contains("script-src 'unsafe-inline' 'unsafe-eval' https://cdn.jsdelivr.net;")
        );
        assert!(
            page.policy
                .contains("connect-src https://cdn.jsdelivr.net;")
        );
        assert!(!page.policy.contains('*'));
        assert!(!page.policy.contains("evil"));
        assert!(!page.policy.contains("localhost"));
    }

    #[test]
    fn the_theme_comes_first_and_cannot_close_its_own_style() {
        let page = locked_page(
            "<style>body{color:red}</style><h1>Hi</h1>".into(),
            theme(),
            Vec::new(),
        );
        let theme_at = page.html.find("--foreground:#1a1a1a").unwrap();
        assert!(theme_at < page.html.find("color:red").unwrap());
        let style = &page.html[..page.html.find("</style>").unwrap()];
        assert!(
            !style.contains("<script") && style.matches('}').count() == 2,
            "{style}"
        );
        assert!(
            page.html
                .contains("font-family:Inter, system-ui, sans-serif")
        );
        assert!(page.html.ends_with("<h1>Hi</h1>"));
    }

    #[test]
    fn a_link_that_connects_before_anything_asks_is_kept_back() {
        let html = "<LINK rel=preconnect href=https://a.example><link rel=\"stylesheet\" href=x.css>\
            <link href=//b.example rel='dns-prefetch'>";
        let page = locked_page(html.into(), theme(), Vec::new());
        assert!(!page.html.contains("a.example") || !page.html.contains("preconnect"));
        assert!(!page.html.contains("dns-prefetch"));
        assert!(page.html.contains("<link rel=\"stylesheet\" href=x.css>"));
    }

    #[test]
    fn the_parser_makes_no_shadow_root_of_the_page() {
        let html = "<template ShadowRootMode=open><iframe srcdoc=x></iframe></template>";
        let page = locked_page(html.into(), theme(), Vec::new());
        assert!(page.html.ends_with(
            "<template data-kept-ShadowRootMode=open><iframe srcdoc=x></iframe></template>"
        ));
    }

    #[test]
    fn only_a_name_with_a_dot_and_a_port_is_a_host() {
        for good in ["cdn.jsdelivr.net", "a-b.example.com:8443", "1.2.3.4"] {
            assert!(is_host(good), "{good}");
        }
        for bad in [
            "",
            "localhost",
            "*.example.com",
            "a b.com",
            "a.com/x",
            "a.com:",
            "[::1]:80",
            "-a.com",
            "a.com;x",
        ] {
            assert!(!is_host(bad), "{bad}");
        }
    }
}
