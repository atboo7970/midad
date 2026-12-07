//! Where `http_get` may connect, and how it fetches.
//!
//! Two things in this workspace fetch a URL: the interpreter (`midad-core`) and
//! the runtime inside a compiled binary (`midad-rt`). They have different
//! permission models, and for a while they had two copies of the rules and two
//! clients, which drifted: the interpreter checked addresses and followed
//! redirects, the compiled binary did neither. This crate is the one copy of
//! both. `plan` decides, `client::fetch_once` fetches, and neither caller can
//! loosen a rule the other enforces.
//!
//! The rules:
//! - A private, loopback, link-local or otherwise non-public address is refused.
//! - The interpreter's exception is a host the program names explicitly in its
//!   `net` list as an IP literal or `localhost` (`"http://127.0.0.1:8080"`).
//!   `"*"` never allows a private address.
//! - A compiled binary has no permission table, so it cannot tell a host the
//!   program named from one it did not: it refuses every private address.
//! - The checked address comes back as a `Pin` and the client resolves the host
//!   to it, so a second DNS answer cannot swap the address between the check and
//!   the connection.
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};

/// True for an address that is not a public unicast address.
pub fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => private_v4(v),
        IpAddr::V6(v) => {
            if let Some(m) = v.to_ipv4_mapped() {
                return private_v4(m);
            }
            let s = v.segments();
            v.is_loopback()
                || v.is_unspecified()
                || v.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local fc00::/7
                || (s[0] & 0xffc0) == 0xfe80 // link local fe80::/10
                || (s[0] == 0x64 && s[1] == 0xff9b) // NAT64 64:ff9b::/96 can reach v4 private
        }
    }
}

fn private_v4(v: Ipv4Addr) -> bool {
    let o = v.octets();
    v.is_loopback()
        || v.is_private()
        || v.is_link_local()
        || v.is_unspecified()
        || v.is_broadcast()
        || v.is_multicast()
        || o[0] == 0 // 0.0.0.0/8
        || (o[0] == 100 && (o[1] & 0xc0) == 64) // carrier-grade NAT 100.64.0.0/10
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // 192.0.0.0/24
        || (o[0] == 198 && (o[1] & 0xfe) == 18) // benchmarking 198.18.0.0/15
        || o[0] >= 240 // reserved
}

/// `scheme://host:port` split out of a URL; the host has its IPv6 brackets off.
fn authority(url: &str) -> Option<(&str, String, u16, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let auth = rest.split(['/', '?', '#']).next()?;
    if auth.contains('@') || auth.is_empty() {
        return None;
    }
    let (host, port) = if let Some(r) = auth.strip_prefix('[') {
        let (h, tail) = r.split_once(']')?;
        (h.to_string(), tail.strip_prefix(':').and_then(|p| p.parse().ok()))
    } else {
        match auth.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), p.parse().ok()),
            None => (auth.to_string(), None),
        }
    };
    let port = port.unwrap_or(if scheme.eq_ignore_ascii_case("https") { 443 } else { 80 });
    Some((scheme, host, port, auth.to_string()))
}

/// Why a request was not planned.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The text is not a URL with a host (`--version`, `not a url`). `http_get`
    /// answers `None` for this, as it always did.
    NoHost,
    /// A host that resolves to a private or local address, or does not resolve.
    Denied(String),
}

/// Who is asking. The interpreter has a `net` list to consult; a compiled
/// binary does not, and says so instead of granting anything.
#[derive(Debug, Clone, Copy)]
pub enum Policy<'a> {
    /// The `net` grants of the running program, as written in its frontmatter.
    Grants(&'a [String]),
    /// A compiled binary: no permission table, so every private address is out.
    PublicOnly,
}

/// The address that was checked, so the client connects to it and not to a
/// second DNS answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    /// The host as written in the URL, without brackets.
    pub host: String,
    pub port: u16,
    pub addr: IpAddr,
}

impl Pin {
    /// `host:port` as a client names the connection it is making.
    pub fn netloc(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    /// The socket the request must go to.
    pub fn socket(&self) -> SocketAddr {
        SocketAddr::new(self.addr, self.port)
    }
}

/// Decide whether `url` may be fetched by a program with these `net` grants.
pub fn plan(url: &str, net: &[String]) -> Result<Option<Pin>, Refusal> {
    plan_with(url, Policy::Grants(net))
}

/// `plan`, for either kind of caller. `Ok(None)` is a URL whose host is an IP
/// literal that needs no pin: there is nothing to resolve.
pub fn plan_with(url: &str, policy: Policy<'_>) -> Result<Option<Pin>, Refusal> {
    let (scheme, host, port, auth) = authority(url).ok_or(Refusal::NoHost)?;
    let net: &[String] = match policy {
        Policy::Grants(net) => net,
        Policy::PublicOnly => &[],
    };
    // A grant that names this authority counts, whether it stops at the origin
    // (`http://127.0.0.1:8811`) or carries a path (`http://127.0.0.1:8811/`).
    // The second form is a prefix grant the checker promises to a computed
    // target (#54); refusing it here for a private address made the promise
    // false one layer down. Which URLs it covers is still `net_ok`'s decision.
    let explicit = net.iter().any(|p| match p.split_once("://") {
        Some((s, rest)) => {
            let host = rest.split(['/', '?', '#']).next().unwrap_or("");
            s.eq_ignore_ascii_case(scheme) && host.eq_ignore_ascii_case(&auth)
        }
        None => false,
    });
    let literal = host.parse::<IpAddr>().ok();
    let local_name = host.eq_ignore_ascii_case("localhost");
    let addrs: Vec<SocketAddr> = match literal {
        Some(ip) => vec![SocketAddr::new(ip, port)],
        None => (host.as_str(), port).to_socket_addrs().map_err(|_| Refusal::Denied(format!("could not resolve `{host}`")))?.collect(),
    };
    if addrs.is_empty() {
        return Err(Refusal::Denied(format!("`{host}` has no address")));
    }
    let may_be_private = explicit && (literal.is_some() || local_name);
    let mut chosen: Option<SocketAddr> = None;
    for a in &addrs {
        if is_private(a.ip()) && !may_be_private {
            return Err(Refusal::Denied(match policy {
                Policy::Grants(_) => format!(
                    "`{host}` is a private or local address ({}); name it explicitly in `net` to allow it",
                    a.ip()
                ),
                Policy::PublicOnly => format!(
                    "{} is not a public address, and a compiled binary cannot tell a host the program named from one it did not",
                    a.ip()
                ),
            }));
        }
        chosen.get_or_insert(*a);
    }
    if literal.is_some() {
        return Ok(None);
    }
    let a = chosen.ok_or_else(|| Refusal::Denied(format!("`{host}` has no address")))?;
    Ok(Some(Pin { host, port, addr: a.ip() }))
}

/// The largest body `http_get` returns.
pub const MAX_BODY: u64 = 16 * 1024 * 1024;

/// How long one request may take.
pub const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

#[cfg(feature = "client")]
pub use client::{absolute_location, fetch_once, fetch_post};

/// The one HTTP client. In-process: no `curl` binary on the host, no proxy
/// environment variables, no `~/.curlrc`.
#[cfg(feature = "client")]
pub mod client {
    use std::io::Read;

    use crate::{Pin, MAX_BODY, TIMEOUT};

    /// Answers every lookup for the checked host with the address `plan`
    /// already validated, so DNS cannot answer differently between the check
    /// and the connection.
    struct Pinned {
        netloc: String,
        addr: std::net::SocketAddr,
    }

    impl ureq::Resolver for Pinned {
        fn resolve(&self, netloc: &str) -> std::io::Result<Vec<std::net::SocketAddr>> {
            if netloc.eq_ignore_ascii_case(&self.netloc) {
                Ok(vec![self.addr])
            } else {
                std::net::ToSocketAddrs::to_socket_addrs(netloc).map(|i| i.collect())
            }
        }
    }

    /// One request, no redirect following: the status, the `location` header and
    /// the body. `None` for any failure, a body over the cap, or a 4xx/5xx.
    pub fn fetch_once(url: &str, pin: Option<&Pin>) -> Option<(u16, String, String)> {
        let mut b = ureq::AgentBuilder::new().redirects(0).timeout(TIMEOUT).user_agent("midad");
        if let Some(p) = pin {
            b = b.resolver(Pinned { netloc: p.netloc(), addr: p.socket() });
        }
        let resp = match b.build().get(url).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(c, r)) if (300..400).contains(&c) => r,
            Err(_) => return None,
        };
        let status = resp.status();
        let location = resp.header("location").unwrap_or("").to_string();
        let mut buf = Vec::new();
        resp.into_reader().take(MAX_BODY + 1).read_to_end(&mut buf).ok()?;
        if buf.len() as u64 > MAX_BODY {
            return None;
        }
        Some((status, location, String::from_utf8_lossy(&buf).into_owned()))
    }

    /// One POST, no redirect following: the status and the body. `None` for any
    /// failure or a body over the cap.
    ///
    /// A 3xx comes back as a status and is not followed. A redirect answers a
    /// POST without having taken its body, and following it would send the body
    /// a second time to a host the caller never named, so the caller answers
    /// `None` and the program decides what to do.
    pub fn fetch_post(url: &str, pin: Option<&Pin>, body: &str, content_type: &str) -> Option<(u16, String)> {
        let mut b = ureq::AgentBuilder::new().redirects(0).timeout(TIMEOUT).user_agent("midad");
        if let Some(p) = pin {
            b = b.resolver(Pinned { netloc: p.netloc(), addr: p.socket() });
        }
        let resp = match b.build().post(url).set("content-type", content_type).send_string(body) {
            Ok(r) => r,
            Err(ureq::Error::Status(c, r)) if (300..400).contains(&c) => r,
            Err(_) => return None,
        };
        let status = resp.status();
        let mut buf = Vec::new();
        resp.into_reader().take(MAX_BODY + 1).read_to_end(&mut buf).ok()?;
        if buf.len() as u64 > MAX_BODY {
            return None;
        }
        Some((status, String::from_utf8_lossy(&buf).into_owned()))
    }

    /// A `location` header as an absolute URL. curl did this for us; the
    /// in-process client leaves it to the caller. Only absolute and
    /// root-relative forms are followed, anything else ends the chain.
    pub fn absolute_location(base: &str, loc: &str) -> Option<String> {
        let lower = loc.to_ascii_lowercase();
        if lower.starts_with("http://") || lower.starts_with("https://") {
            return Some(loc.to_string());
        }
        if loc.starts_with('/') && !loc.starts_with("//") {
            let (scheme, rest) = base.split_once("://")?;
            let host = rest.split(['/', '?', '#']).next()?;
            return Some(format!("{scheme}://{host}{loc}"));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn private_addresses_are_private() {
        for a in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(is_private(a.parse().expect("literal")), "{a} should be private");
        }
        for a in ["8.8.8.8", "1.1.1.1", "93.184.216.34", "2606:4700::1111"] {
            assert!(!is_private(a.parse().expect("literal")), "{a} should be public");
        }
    }

    #[test]
    fn a_compiled_binary_refuses_a_private_literal_without_a_grant_list() {
        let why = plan_with("http://127.0.0.1:8080/x", Policy::PublicOnly).expect_err("refused");
        let Refusal::Denied(why) = why else { panic!("expected Denied") };
        assert!(why.contains("127.0.0.1"), "{why}");
        assert!(why.contains("compiled binary"), "{why}");
    }

    #[test]
    fn a_named_host_is_allowed_only_with_the_grant_that_names_it() {
        let url = "http://127.0.0.1:8080/x";
        assert!(plan(url, &[]).is_err());
        assert!(plan(url, &["*".to_string()]).is_err());
        assert!(plan(url, &["http://127.0.0.1:8080".to_string()]).is_ok());
    }

    #[test]
    fn a_url_without_a_host_is_no_host() {
        assert_eq!(plan("not a url", &[]), Err(Refusal::NoHost));
    }

    #[test]
    fn a_public_literal_needs_no_pin_and_a_pin_names_its_socket() {
        assert_eq!(plan_with("http://8.8.8.8/x", Policy::PublicOnly), Ok(None));
        let pin = Pin { host: "example.com".to_string(), port: 8080, addr: "8.8.8.8".parse().expect("ip") };
        assert_eq!(pin.netloc(), "example.com:8080");
        assert_eq!(pin.socket(), "8.8.8.8:8080".parse().expect("socket"));
        let v6 = Pin { host: "::1".to_string(), port: 443, addr: "::1".parse().expect("ip") };
        assert_eq!(v6.netloc(), "[::1]:443");
    }
}
