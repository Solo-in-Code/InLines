#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""InLines' version, kept the same in every app.

    python3 scripts/version.py              show the version of every part
    python3 scripts/version.py set 0.2.0    set it everywhere (build numbers go up by one)
    python3 scripts/version.py check 0.2.0  fail unless every part and CHANGELOG.md have it

The parts: Cargo.toml (core, Linux app, command line), Android (versionName and
versionCode), Apple (MARKETING_VERSION and CURRENT_PROJECT_VERSION), the Linux
metainfo (the release list shown by software centres) and Windows.
"""
import datetime
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SEMVER = re.compile(r"^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$")

# (file, pattern with one group: the version)
PARTS = [
    ("Cargo.toml", r'\[workspace\.package\]\nversion = "([^"]+)"'),
    ("android/app/build.gradle.kts", r'versionName = "([^"]+)"'),
    ("apple/Config/Common.xcconfig", r"MARKETING_VERSION = (\S+)"),
    ("linux/data/app.inlines.InLines.metainfo.xml", r'<releases>\s*<release version="([^"]+)"'),
    ("windows/InLines/InLines.csproj", r"<Version>([^<]+)</Version>"),
]
COUNTERS = [
    ("android/app/build.gradle.kts", r"versionCode = (\d+)"),
    ("apple/Config/Common.xcconfig", r"CURRENT_PROJECT_VERSION = (\d+)"),
]


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def write(path, text):
    (ROOT / path).write_text(text, encoding="utf-8")


def current():
    out = {}
    for path, pat in PARTS:
        m = re.search(pat, read(path))
        out[path] = m.group(1) if m else None
    return out


def replace_group(text, pat, value):
    m = re.search(pat, text)
    if not m:
        raise SystemExit(f"pattern not found: {pat}")
    return text[: m.start(1)] + value + text[m.end(1):]


def set_version(v):
    if not SEMVER.match(v):
        raise SystemExit(f"not a version (like 1.2.3 or 1.2.3-beta.1): {v}")
    numeric = v.split("-")[0]
    for path, pat in PARTS:
        text = read(path)
        if path.endswith("metainfo.xml"):
            if f'<release version="{v}"' not in text:
                today = datetime.date.today().isoformat()
                text = text.replace("<releases>", f'<releases>\n    <release version="{v}" date="{today}"/>', 1)
        else:
            text = replace_group(text, pat, v)
        write(path, text)
    for path, pat in COUNTERS:
        text = read(path)
        n = int(re.search(pat, text).group(1)) + 1
        write(path, replace_group(text, pat, str(n)))
    # Windows packages need four numbers.
    path = "windows/InLines/Package.appxmanifest"
    write(path, replace_group(read(path), r'Identity [^>]*Version="([^"]+)"', numeric + ".0"))
    subprocess.run(["cargo", "update", "--workspace", "--offline", "--quiet"], cwd=ROOT, check=True)
    if f"## {v}" not in read("CHANGELOG.md"):
        print(f"Now move the notes under “## Unreleased” in CHANGELOG.md to “## {v}”.")
    print(f"Version {v} set.")


def check(v):
    bad = {p: got for p, got in current().items() if got != v}
    changelog = read("CHANGELOG.md")
    if not re.search(rf"^## {re.escape(v)}\b", changelog, re.M):
        bad["CHANGELOG.md"] = "no “## " + v + "” section"
    if bad:
        for p, got in bad.items():
            print(f"::error file={p}::{p} has {got}, the tag says {v}")
        raise SystemExit(1)
    print(f"Every part is at {v}.")


def notes(v):
    """The CHANGELOG.md section of version v (for the release page)."""
    m = re.search(rf"^## {re.escape(v)}\b[^\n]*\n(.*?)(?=^## |\Z)", read("CHANGELOG.md"), re.M | re.S)
    print(m.group(1).strip() if m else "")


if __name__ == "__main__":
    args = sys.argv[1:]
    if not args:
        for p, got in current().items():
            print(f"{got:12} {p}")
    elif args[0] == "set" and len(args) == 2:
        set_version(args[1])
    elif args[0] == "check" and len(args) == 2:
        check(args[1])
    elif args[0] == "notes" and len(args) == 2:
        notes(args[1])
    else:
        raise SystemExit(__doc__)
