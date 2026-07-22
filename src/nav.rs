// ============================================================
//  macondo — nav
//  navigate(url): fixup -> fetch -> parse. Style/layout happen at
//  render time (viewport-dependent). History: later.
// ============================================================
use crate::net::{self, NetworkError};
use crate::parse::{self, dom::Dom, Diagnostic};

pub fn navigate(url: &str) -> Result<(Dom, Vec<Diagnostic>), NetworkError> {
    let html = net::fetch_website_html(url)?;
    Ok(parse::parse(&html))
}

// Resolve a link's href against the page it was found on.
pub fn resolve_url(current: &str, href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") {
        href.to_string()
    } else if href.starts_with('/') {
        let rest = current.trim_start_matches("https://").trim_start_matches("http://");
        let host = rest.split('/').next().unwrap_or("");
        let scheme = if current.starts_with("https") { "https" } else { "http" };
        format!("{}://{}{}", scheme, host, href)
    } else {
        // relative/fragment links: not yet supported
        String::new()
    }
}
