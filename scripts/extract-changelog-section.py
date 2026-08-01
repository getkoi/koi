#!/usr/bin/env python3
"""Extract a Keep a Changelog section for GitHub Release notes."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


def section(text: str, heading: str) -> str | None:
    pat = rf"^## \[({re.escape(heading)})\][^\n]*\n(.*?)(?=^## |\Z)"
    m = re.search(pat, text, re.M | re.S)
    return m.group(2).strip() if m else None


def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("version", help="Semver without leading v, e.g. 0.1.0")
    p.add_argument(
        "--changelog",
        type=Path,
        default=Path("CHANGELOG.md"),
        help="Path to CHANGELOG.md",
    )
    p.add_argument(
        "-o",
        "--output",
        type=Path,
        required=True,
        help="Write notes to this file",
    )
    args = p.parse_args()

    if args.changelog.is_file():
        text = args.changelog.read_text(encoding="utf-8")
        body = (
            section(text, args.version)
            or section(text, "Unreleased")
            or f"Release v{args.version}."
        )
    else:
        body = f"Release v{args.version}."

    args.output.write_text(body + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
