#!/usr/bin/env python3
"""Tell IndexNow about the pages this deploy published.

IndexNow is one POST: the host, the key, where the key is served, and the URLs.
Bing, Yandex, Seznam and Naver share one submission between them, so a page
submitted here does not need anyone to ask each engine. The key is one line in
website/indexnow.txt, committed once; the build copies it to the site root, and
this script refuses to submit until that file answers over HTTPS, because the
protocol proves ownership by fetching it.

    python3 website/indexnow_ping.py             # submit what the site serves now
    python3 website/indexnow_ping.py --dry-run   # print the URLs, submit nothing

The URLs are read from the deployed sitemap, not from the build directory: what
is submitted has to be what is actually served, or an engine is told about a
page that answers 404.
"""
from __future__ import annotations

import argparse
import json
import pathlib
import sys
import time
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET

SITE = "https://midad.dev"
HOST = "midad.dev"
ENDPOINT = "https://api.indexnow.org/indexnow"
KEY_FILE = pathlib.Path(__file__).resolve().parent / "indexnow.txt"
SITEMAP = SITE + "/sitemap.xml"


def key() -> str:
    if not KEY_FILE.exists():
        sys.exit(f"indexnow: {KEY_FILE} is missing")
    value = KEY_FILE.read_text().strip()
    if not value:
        sys.exit(f"indexnow: {KEY_FILE} is empty")
    return value


def get(url: str, timeout: int = 20) -> tuple[int, bytes]:
    req = urllib.request.Request(url, headers={"user-agent": "midad-indexnow/1"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()
    except urllib.error.URLError as error:
        return 0, str(error.reason).encode()


def wait_for_key(key_value: str, seconds: int) -> None:
    """The key file has to answer before the submission means anything.

    A deploy takes a minute to become the thing the host serves, and IndexNow
    fetches this file to check the submitter owns the site. Waiting for it is
    the difference between a submission that is accepted and one that is dropped
    because the key 404s.
    """
    where = f"{SITE}/{key_value}.txt"
    deadline = time.monotonic() + seconds
    while True:
        status, body = get(where)
        if status == 200 and body.decode("utf-8", "replace").strip() == key_value:
            print(f"indexnow: {where} answers the key")
            return
        if time.monotonic() > deadline:
            sys.exit(f"indexnow: {where} answered {status} after {seconds}s, not the key; "
                     "nothing was submitted")
        time.sleep(5)


def sitemap_urls() -> list[str]:
    status, body = get(SITEMAP)
    if status != 200:
        sys.exit(f"indexnow: {SITEMAP} answered {status}")
    root = ET.fromstring(body)
    ns = {"s": "http://www.sitemaps.org/schemas/sitemap/0.9"}
    urls = [loc.text.strip() for loc in root.findall(".//s:url/s:loc", ns) if loc.text]
    if not urls:
        sys.exit(f"indexnow: {SITEMAP} has no <loc> entries")
    return urls


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--dry-run", action="store_true", help="print the URLs and stop")
    parser.add_argument("--wait", type=int, default=180,
                        help="seconds to wait for the key file to be served (default 180)")
    args = parser.parse_args()

    key_value = key()
    if args.dry_run:
        urls = sitemap_urls()
        print(f"indexnow: {len(urls)} URLs, host {HOST}, key {key_value[:6]}…")
        for url in urls:
            print("  " + url)
        return 0

    wait_for_key(key_value, args.wait)
    urls = sitemap_urls()
    payload = json.dumps({
        "host": HOST,
        "key": key_value,
        "keyLocation": f"{SITE}/{key_value}.txt",
        "urlList": urls,
    }).encode()
    request = urllib.request.Request(
        ENDPOINT, data=payload, method="POST",
        headers={"content-type": "application/json; charset=utf-8",
                 "user-agent": "midad-indexnow/1"})
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            status, body = response.status, response.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as error:
        status, body = error.code, error.read().decode("utf-8", "replace")
    except urllib.error.URLError as error:
        sys.exit(f"indexnow: the request failed: {error.reason}")
    print(f"indexnow: submitted {len(urls)} URLs, answered {status} {body.strip()}")
    # 200 is "accepted", 202 is "accepted, key pending validation". Both mean the
    # submission is in; anything else is a build failure, not a warning.
    return 0 if status in (200, 202) else 1


if __name__ == "__main__":
    sys.exit(main())
