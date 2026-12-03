#!/usr/bin/env python3
"""Abuse a running midad server and report what it answers.

usage: python3 bench/stress.py HOST:PORT
Start a server first, for example:
  target/release/midad run bench/health.md      # listens on 127.0.0.1:9101
"""
import socket
import sys
import time


def one(addr, raw, timeout=3):
    host, port = addr.rsplit(":", 1)
    s = socket.create_connection((host, int(port)), timeout=timeout)
    s.sendall(raw)
    out = b""
    try:
        while len(out) < 200:
            b = s.recv(65536)
            if not b:
                break
            out += b
    except socket.timeout:
        pass
    s.close()
    return out.split(b"\r\n")[0].decode(errors="replace") or "(no response)"


def main():
    addr = sys.argv[1] if len(sys.argv) > 1 else "127.0.0.1:9101"
    big = b'{"x": "' + b"a" * (2 * 1024 * 1024) + b'"}'
    cases = {
        "malformed request line": b"GARBAGE\r\n\r\n",
        "2MB body": b"POST /health HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: "
        + str(len(big)).encode()
        + b"\r\n\r\n"
        + big,
        "invalid json body": b"POST /health HTTP/1.1\r\nHost: x\r\nContent-Length: 7\r\n\r\n{bad js",
        "bad content-length": b"POST /health HTTP/1.1\r\nHost: x\r\nContent-Length: abc\r\n\r\nx",
        "unknown method": b"FROB /health HTTP/1.1\r\nHost: x\r\n\r\n",
        "http/1.0 without host": b"GET /health HTTP/1.0\r\n\r\n",
        "8000-byte url": b"GET /" + b"a" * 8000 + b" HTTP/1.1\r\nHost: x\r\n\r\n",
        "200 headers": b"GET /health HTTP/1.1\r\nHost: x\r\n"
        + b"".join(b"X-H%d: v\r\n" % i for i in range(200))
        + b"\r\n",
    }
    for name, raw in cases.items():
        try:
            print("%-24s -> %s" % (name, one(addr, raw)))
        except OSError as e:
            print("%-24s -> connection error: %s" % (name, e))
    # a client that vanishes mid-request must not wedge the server
    host, port = addr.rsplit(":", 1)
    s = socket.create_connection((host, int(port)), timeout=2)
    s.sendall(b"GET /health HTTP/1.1\r\nHost")
    s.close()
    time.sleep(0.5)
    print("%-24s -> %s" % ("still alive", one(addr, b"GET /health HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")))


if __name__ == "__main__":
    main()
