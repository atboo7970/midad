//! Where `http_get` may connect.
//!
//! Two things in this workspace fetch a URL: the interpreter (`midad-core`) and
//! the runtime inside a compiled binary (`midad-rt`). They have different
//! permission models, and for a while they had two copies of these rules, which
//! drifted: the interpreter checked addresses and the compiled binary did not.
//! This crate is the one copy. `plan` decides, both of them ask it, and neither
//! can loosen a rule the other enforces.
//!
//! The rules:
//! - A private, loopback, link-local or otherwise non-public address is refused.
//! - The interpreter's exception is a host the program names explicitly in its
//!   `net` list as an IP literal or `localhost` (`"http://127.0.0.1:8080"`).
//!   `"*"` never allows a private address.
//! - A compiled binary has no permission table, so it cannot tell a host the
//!   program named from one it did not: it refuses every private address.
//! - The checked address comes back as a pin (`curl --resolve` for a native
//!   binary, the client's resolver for the interpreter), so a second DNS answer
//!   cannot swap the address between the check and the connection.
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

/// Decide whether `url` may be fetched by a program with these `net` grants.
/// `Ok(Some(arg))` is a `--resolve` value that pins the checked address;
/// `Ok(None)` needs no pin (an IP literal).
pub fn plan(url: &str, net: &[String]) -> Result<Option<String>, Refusal> {
    plan_with(url, Policy::Grants(net))
}

/// `plan`, for either kind of caller.
pub fn plan_with(url: &str, policy: Policy<'_>) -> Result<Option<String>, Refusal> {
    let (scheme, host, port, auth) = authority(url).ok_or(Refusal::NoHost)?;
    let net: &[String] = match policy {
        Policy::Grants(net) => net,
        Policy::PublicOnly => &[],
    };
    let explicit = net.iter().any(|p| p.eq_ignore_ascii_case(&format!("{scheme}://{auth}")));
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
    let ip = match a.ip() {
        IpAddr::V6(v) => format!("[{v}]"),
        IpAddr::V4(v) => v.to_string(),
    };
    Ok(Some(format!("{host}:{port}:{ip}")))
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
}
