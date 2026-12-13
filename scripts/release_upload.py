#!/usr/bin/env python3
"""Publish dist-release/fluxen-ui-<tag>.tar.gz as a GitHub release.

Reads the token from ~/.config/gh/hosts.yml (never prints it), creates the release if it is not
there yet, and uploads the archive as its asset. Idempotent: re-running replaces nothing and reports
what it found.
"""

import json
import pathlib
import re
import sys
import urllib.request

REPO = "orbsh/fluxen"
API = "https://api.github.com"


def token() -> str:
    text = pathlib.Path.home().joinpath(".config/gh/hosts.yml").read_text()
    match = re.search(r"oauth_token:\s*(\S+)", text)
    if not match:
        sys.exit("no oauth_token in ~/.config/gh/hosts.yml")
    return match.group(1)


def call(tok: str, method: str, url: str, body: dict | None = None, ctype: str = "application/json"):
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("Authorization", f"Bearer {tok}")
    req.add_header("Accept", "application/vnd.github+json")
    if data is not None:
        req.add_header("Content-Type", ctype)
    with urllib.request.urlopen(req, timeout=120) as r:
        raw = r.read()
    return json.loads(raw) if raw else {}


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        return sys.exit(__doc__)
    tag, notes = argv[1], argv[2]
    asset_path = pathlib.Path(f"dist-release/fluxen-ui-{tag}.tar.gz")
    if not asset_path.exists():
        return sys.exit(f"missing {asset_path} — run scripts/ui_dist.py --tag {tag} first")
    tok = token()

    try:
        rel = call(tok, "GET", f"{API}/repos/{REPO}/releases/tags/{tag}")
        print(f"release {tag} already exists: {rel['html_url']}")
    except urllib.error.HTTPError as e:
        if e.code != 404:
            raise
        rel = call(
            tok,
            "POST",
            f"{API}/repos/{REPO}/releases",
            {"tag_name": tag, "name": f"fluxen {tag}", "body": notes, "draft": False},
        )
        print(f"created release {tag}: {rel['html_url']}")

    assets = {a["name"]: a for a in rel.get("assets", [])}
    name = asset_path.name
    if name in assets:
        size, state = assets[name]["size"], assets[name]["state"]
        print(f"asset already there: {name} ({size:,} B, {state})")
        return 0

    blob = asset_path.read_bytes()
    upload = rel["upload_url"].split("{")[0] + f"?name={name}"
    req = urllib.request.Request(upload, data=blob, method="POST")
    req.add_header("Authorization", f"Bearer {tok}")
    req.add_header("Content-Type", "application/gzip")
    req.add_header("Accept", "application/vnd.github+json")
    with urllib.request.urlopen(req, timeout=300) as r:
        out = json.loads(r.read())
    print(f"uploaded {name}: {out['size']:,} B, state={out['state']}")

    again = call(tok, "GET", f"{API}/repos/{REPO}/releases/tags/{tag}")
    print("verify:", [(a["name"], a["size"], a["state"]) for a in again["assets"]])
    print("url:", again["html_url"])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
