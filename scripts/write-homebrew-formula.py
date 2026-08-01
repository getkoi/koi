#!/usr/bin/env python3
"""Write Formula/koi.rb for getkoi/homebrew-tap from release metadata."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path
from string import Template

TEMPLATE = Template(
    """\
class Koi < Formula
  desc "Framework for long multi-session engineering projects"
  homepage "https://github.com/getkoi/koi"
  version "$version"
  license "MIT"

  depends_on :macos

  on_macos do
    on_arm do
      url "https://github.com/getkoi/koi/releases/download/v$version/koi-v$version-aarch64-apple-darwin.tar.gz"
      sha256 "$arm_sha"
    end
    on_intel do
      url "https://github.com/getkoi/koi/releases/download/v$version/koi-v$version-x86_64-apple-darwin.tar.gz"
      sha256 "$intel_sha"
    end
  end

  def install
    bin.install "koi", "yokai"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/koi --version")
    assert_match version.to_s, shell_output("#{bin}/yokai --version")
  end
end
"""
)


def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("output", type=Path, help="Path to Formula/koi.rb")
    p.add_argument("--version", required=True)
    p.add_argument("--arm-sha", required=True)
    p.add_argument("--intel-sha", required=True)
    args = p.parse_args()

    args.output.parent.mkdir(parents=True, exist_ok=True)
    content = TEMPLATE.substitute(
        version=args.version,
        arm_sha=args.arm_sha,
        intel_sha=args.intel_sha,
    )
    args.output.write_text(content, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
