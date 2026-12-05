#![allow(clippy::expect_used)]
//! `http_get` must not reach private or local addresses through a granted name
//! or a wildcard, and an explicit literal grant must still work.
use midad_core::netguard::{is_private, plan};
use std::net::IpAddr;

fn ip(s: &str) -> IpAddr {
    s.parse().expect("ip")
}

#[test]
fn private_ranges_are_private() {
    for a in ["127.0.0.1", "10.1.2.3", "172.16.0.1", "172.31.255.255", "192.168.1.1", "169.254.169.254", "0.0.0.0", "100.64.0.1", "198.18.0.1", "224.0.0.1", "255.255.255.255", "240.0.0.1", "::1", "::", "fe80::1", "fc00::1", "fd12::1", "::ffff:127.0.0.1", "::ffff:10.0.0.1", "64:ff9b::7f00:1", "ff02::1"] {
        assert!(is_private(ip(a)), "{a}");
    }
}

#[test]
fn public_addresses_are_not_private() {
    for a in ["8.8.8.8", "1.1.1.1", "172.15.0.1", "172.32.0.1", "100.63.0.1", "198.20.0.1", "2606:4700:4700::1111", "::ffff:8.8.8.8"] {
        assert!(!is_private(ip(a)), "{a}");
    }
}

#[test]
fn a_wildcard_does_not_allow_private_literals() {
    let net = vec!["*".to_string()];
    for u in ["http://127.0.0.1/", "http://169.254.169.254/latest/meta-data", "http://[::1]:8080/", "http://10.0.0.5:9000/x", "http://localhost/"] {
        assert!(plan(u, &net).is_err(), "{u}");
    }
}

#[test]
fn an_explicit_literal_grant_allows_it_and_only_that_host() {
    let net = vec!["http://127.0.0.1:8080".to_string()];
    assert_eq!(plan("http://127.0.0.1:8080/x", &net), Ok(None));
    assert!(plan("http://127.0.0.1:9090/x", &net).is_err());
    assert!(plan("http://10.0.0.1:8080/x", &net).is_err());
    let net = vec!["http://localhost:3000".to_string()];
    assert!(plan("http://localhost:3000/x", &net).is_ok());
}

#[test]
fn userinfo_and_empty_hosts_are_refused() {
    let net = vec!["*".to_string()];
    assert_eq!(plan("not a url", &net), Err(midad_core::netguard::Refusal::NoHost));
    assert!(plan("http://good.example@127.0.0.1/", &net).is_err());
    assert!(plan("http:///x", &net).is_err());
    assert!(plan("not a url", &net).is_err());
}

#[test]
fn a_public_literal_needs_no_pin() {
    assert_eq!(plan("https://8.8.8.8/", &["*".to_string()]), Ok(None));
}
