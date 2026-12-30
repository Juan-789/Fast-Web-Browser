use crate::net::NetworkError::DnsResolutionFailed;
use std::net::SocketAddr;
use std::time::Duration;
// ============================================================
//  macondo — nav
//  fetch(url): raw bytes only. Parsing, style, and layout are all
//  Page's job (Page::navigate) — nav doesn't touch the pipeline.
//  History: later.
// ============================================================
use crate::net::{self, NetworkError};

pub fn fetch(url: &str) -> Result<Vec<u8>, NetworkError> {
    net::fetch_website_html(url)
}

pub fn rendering_example_url() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/rendering/index.html")
        .replace('\\', "/");
    format!("file:///{}", path.trim_start_matches('/'))
}

// Resolve a link's href against the page it was found on.
pub fn resolve_relative_url(current: &str, href: &str) -> String { // in the future we can do a spoofing check
    if href.starts_with("http://") || href.starts_with("https://") {
        href.to_string()
    } else if href.starts_with('#') {
        format!("{}{href}", current.split('#').next().unwrap_or(current))
    } else if href.starts_with('/') {
        let rest = current.trim_start_matches("https://").trim_start_matches("http://");
        let host = rest.split('/').next().unwrap_or("");
        let scheme = if current.starts_with("https") { "https" } else { "http" };
        format!("{}://{}{}", scheme, host, href)
    } else {
        let without_fragment = current.split('#').next().unwrap_or(current);
        let Some(scheme_end) = without_fragment.find("://") else {
            return href.to_string();
        };
        let after_scheme = scheme_end + 3;
        let path_start = without_fragment[after_scheme..]
            .find('/')
            .map(|offset| after_scheme + offset)
            .unwrap_or(without_fragment.len());
        let origin = &without_fragment[..path_start];
        let directory = if path_start == without_fragment.len() {
            origin
        } else {
            let directory_end = without_fragment.rfind('/').unwrap_or(path_start);
            &without_fragment[..directory_end]
        };
        normalize_url_path(&format!("{directory}/{href}"), origin)
    }
}

fn normalize_url_path(url: &str, origin: &str) -> String {
    let suffix_start = url.find(['?', '#']).unwrap_or(url.len());
    let (path, suffix) = url.split_at(suffix_start);
    let path_after_origin = path.strip_prefix(origin).unwrap_or(path);
    let mut segments = Vec::new();
    for segment in path_after_origin.split('/') {
        match segment {
            "" | "." => {}
            ".." => { segments.pop(); }
            other => segments.push(other),
        }
    }
    format!("{origin}/{}{}", segments.join("/"), suffix)
}

pub fn url_fixup(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file:///") {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_root_and_path_relative_stylesheets() {
        assert_eq!(
            resolve_relative_url("https://example.com/posts/page.html", "/css/site.css"),
            "https://example.com/css/site.css",
        );
        assert_eq!(
            resolve_relative_url("https://example.com/posts/page.html", "css/site.css"),
            "https://example.com/posts/css/site.css",
        );
        assert_eq!(
            resolve_relative_url("https://example.com/posts/page.html", "../css/site.css"),
            "https://example.com/css/site.css",
        );
        assert_eq!(
            resolve_relative_url("https://example.com", "css/site.css"),
            "https://example.com/css/site.css",
        );
    }
}
