use crate::net::NetworkError::DnsResolutionFailed;
use std::net::SocketAddr;
use std::time::Duration;
// ============================================================
//  macondo — nav
//  navigate(url): fixup -> fetch -> parse. Style/layout happen at
//  render time (viewport-dependent). History: later.
// ============================================================
use crate::net::{self, NetworkError};
use crate::parse::{self, dom::Dom, Diagnostic};

pub fn navigate(url: &str) -> Result<(Dom, Vec<Diagnostic>), NetworkError> {
    let html = net::fetch_website_html(url)?;
    println!("navigate {:?}", &html);
    Ok(parse::parse(&html))
}

// Resolve a link's href against the page it was found on.
pub fn resolve_relative_url(current: &str, href: &str) -> String { // in the future we can do a spoofing check
    if href.starts_with("http://") || href.starts_with("https://") {
        href.to_string()
    } else if href.starts_with('/') {
        let rest = current.trim_start_matches("https://").trim_start_matches("http://");
        let host = rest.split('/').next().unwrap_or("");
        let scheme = if current.starts_with("https") { "https" } else { "http" };
        format!("{}://{}{}", scheme, host, href)
    } else {
        // relative/fragment links: not yet supported
        href.to_string()
    }
}

pub fn url_fixup(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        return url.to_string();
    }

    // resolve host once — DNS result is scheme-independent
    let addrs = match net::dns_lookup(url, 443) {
        Ok(addrs) => addrs,
        Err(_) => return String::from("broken url"), // or a proper error type — see below
    };

    let timeout = Duration::from_secs(3); // pick something sane

    // try https first
    for addr in &addrs {
        let https_addr = SocketAddr::new(addr.ip(), 443);
        if net::tcp_connect(https_addr, timeout).is_ok() {
            return format!("https://{}", url);
        }
    }

    // fall back to http
    for addr in &addrs {
        let http_addr = SocketAddr::new(addr.ip(), 80);
        if net::tcp_connect(http_addr, timeout).is_ok() {
            return format!("http://{}", url);
        }
    }

    String::from("broken url")
}