//! Minimal keep-alive HTTP/1.1 load generator (std only).
//! usage: midad-bench HOST:PORT PATH CONNECTIONS SECONDS
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 5 {
        eprintln!("usage: midad-bench HOST:PORT PATH CONNECTIONS SECONDS");
        std::process::exit(2);
    }
    let (addr, path) = (a[1].clone(), a[2].clone());
    let conns: usize = a[3].parse().unwrap_or(8);
    let secs: u64 = a[4].parse().unwrap_or(5);
    let stop = Arc::new(AtomicBool::new(false));
    let ok = Arc::new(AtomicU64::new(0));
    let bad = Arc::new(AtomicU64::new(0));
    let req = format!("GET {path} HTTP/1.1\r\nHost: bench\r\nConnection: keep-alive\r\n\r\n");
    let mut hs = vec![];
    for _ in 0..conns {
        let (addr, req, stop, ok, bad) = (addr.clone(), req.clone(), stop.clone(), ok.clone(), bad.clone());
        hs.push(std::thread::spawn(move || {
            let Ok(mut s) = TcpStream::connect(&addr) else { bad.fetch_add(1, Ordering::Relaxed); return };
            let _ = s.set_nodelay(true);
            let mut buf = vec![0u8; 65536];
            while !stop.load(Ordering::Relaxed) {
                if s.write_all(req.as_bytes()).is_err() { bad.fetch_add(1, Ordering::Relaxed); return }
                let mut got = Vec::new();
                loop {
                    let Ok(n) = s.read(&mut buf) else { bad.fetch_add(1, Ordering::Relaxed); return };
                    if n == 0 { bad.fetch_add(1, Ordering::Relaxed); return }
                    got.extend_from_slice(&buf[..n]);
                    if let Some(h) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&got[..h]).to_lowercase();
                        let cl = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                        if got.len() >= h + 4 + cl {
                            if head.starts_with("http/1.1 200") { ok.fetch_add(1, Ordering::Relaxed); } else { bad.fetch_add(1, Ordering::Relaxed); }
                            break;
                        }
                    }
                }
            }
        }));
    }
    let t = Instant::now();
    std::thread::sleep(Duration::from_secs(secs));
    stop.store(true, Ordering::Relaxed);
    for h in hs { let _ = h.join(); }
    let el = t.elapsed().as_secs_f64();
    let n = ok.load(Ordering::Relaxed);
    println!("requests_ok={n} errors={} seconds={el:.2} req_per_sec={:.0}", bad.load(Ordering::Relaxed), n as f64 / el);
}
