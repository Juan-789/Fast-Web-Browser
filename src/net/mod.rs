// ============================================================
//  macondo — net
//  tcp, tls, http/1.0. Fetches a URL and hands back the response body.
// ============================================================
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs, SocketAddr};
use std::time::Duration;
use rustls::pki_types::ServerName;
use rustls_native_certs::load_native_certs;
use rustls::{ClientConfig, ClientConnection, StreamOwned, server};
use std::sync::Arc;

enum Scheme { Http, Https, File }

struct ParsedUrl {
    scheme: Scheme,
    host:   String,
    port:   u16,
    path:   String,
}

fn parse_url(url: &str) -> Result<ParsedUrl, NetworkError> {
    let (scheme, rest) = if url.starts_with("https://") {
        (Scheme::Https, &url[8..])
    } else if url.starts_with("http://") {
        (Scheme::Http, &url[7..])
    } else if let Some(path) = url.strip_prefix("file://") {
        let path = path.split(['?', '#']).next().unwrap_or("");
        if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') {
            return Err(NetworkError::InvalidUrl(url.to_owned()));
        }
        #[cfg(windows)]
        let path = path.strip_prefix('/').filter(|p| {
            p.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                && p.as_bytes().get(1..3) == Some(b":/")
        }).ok_or_else(|| NetworkError::InvalidUrl(url.to_owned()))?;
        return Ok(ParsedUrl { scheme: Scheme::File, host: String::new(), port: 0, path: path.to_owned() });
    } else {
        return Err(NetworkError::InvalidUrl(url.to_string()));
    };

    let (host_port, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None    => (rest, "/".to_string()),
    };

    let (host, port) = match host_port.find(':') {
        Some(i) => (host_port[..i].to_string(), host_port[i+1..].parse().unwrap_or(80)),
        None    => (host_port.to_string(), if matches!(scheme, Scheme::Https) { 443 } else { 80 }),
    };

    Ok(ParsedUrl { scheme, host, port, path })
}

fn tls_config() -> Arc<ClientConfig> {
    let certs = load_native_certs().certs;
    let mut root_store = rustls::RootCertStore::empty();
    for cert in certs {
        root_store.add(cert).ok();
    }
    Arc::new(
        ClientConfig::builder()
            .with_root_certificates(root_store)
            .with_no_client_auth()
    )
}

#[derive(Debug)]
pub enum NetworkError {
    Connect(io::Error),
    Write(io::Error),
    Read(io::Error),
    InvalidUrl(String),
    DnsResolutionFailed(String),
    ConnectionFailed(String),
    BadResponse,
}

impl From<io::Error> for NetworkError {
    fn from(e: io::Error) -> Self {
        NetworkError::Connect(e) // you'll want to be more specific later
    }
}

pub fn fetch_website_html(url: &str) -> Result<Vec<u8>, NetworkError> {
    //only positive results are like 200s, bad results go up to 500s
    let parsed = parse_url(url)?;
    let request = format!(
        "GET {} HTTP/1.0\r\nHost: {}\r\nConnection: close\r\n\r\n",
        parsed.path, parsed.host
    );

    let mut raw = Vec::new();

    match parsed.scheme {
        Scheme::File => return std::fs::read(&parsed.path).map_err(NetworkError::Read),
        Scheme::Http => {
            let mut stream = TcpStream::connect((parsed.host.as_str(), parsed.port)).map_err(NetworkError::Connect)?;
            stream.write_all(request.as_bytes()).map_err(NetworkError::Write)?;
            stream.read_to_end(&mut raw).map_err(NetworkError::Read)?;
        }
        Scheme::Https => {
            let tcp = TcpStream::connect((parsed.host.as_str(), parsed.port)).map_err(NetworkError::Connect)?;
            let server_name = ServerName::try_from(parsed.host.clone())
                .map_err(|_| NetworkError::InvalidUrl(parsed.host.clone()))?;
            let conn = ClientConnection::new(tls_config(), server_name.clone())
                .map_err(|_| NetworkError::BadResponse)?;
            println!("here? {:?} {:?}", server_name.clone(), &conn);

            let mut stream = StreamOwned::new(conn, tcp);
            stream.write_all(request.as_bytes()).map_err(NetworkError::Write)?;
            stream.read_to_end(&mut raw).map_err(NetworkError::Read)?;
        }
    }

    // strip headers — body starts after the first \r\n\r\n
    let body_start = raw.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .unwrap_or(0);

    Ok(raw[body_start..].to_vec())
}

pub fn dns_lookup(host: &str, port: u16) -> Result<Vec<SocketAddr>, NetworkError>{
    //ipv6 is ::1::443
    let addrs = (host, port)
        .to_socket_addrs()
        .map_err(|e| NetworkError::DnsResolutionFailed(e.to_string()))?
        .collect::<Vec<SocketAddr>>();

    if addrs.is_empty() {
    return Err(NetworkError::DnsResolutionFailed(host.to_string()))
    }

    Ok(addrs)
}



pub fn tcp_connect(addr: SocketAddr, timeout: Duration) -> Result<TcpStream, NetworkError> {
    let tcp = TcpStream::connect_timeout(&addr, timeout)
        .map_err(NetworkError::Connect)?;
    Ok(tcp)
}
