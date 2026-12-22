#!/usr/bin/env python3
"""Write the Dioxus updater manifest (latest.json) for a signed release asset.

Usage: latest-json.py <version> <signature-file> <output>
Reads GITHUB_REPOSITORY and GITHUB_REF_NAME from the environment.
"""
import json
import os
import pathlib
import sys
from datetime import datetime, timezone


def main() -> int:
    if len(sys.argv) != 4:
        print(__doc__, file=sys.stderr)
        return 2
    version, signature_file, output = sys.argv[1:]
    repository = os.environ.get("GITHUB_REPOSITORY", "STIFLEUR390/story-creator-dx")
    tag = os.environ.get("GITHUB_REF_NAME", f"v{version}")
    signature = pathlib.Path(signature_file).read_text()
    data = {
        "version": version,
        "notes": os.environ.get("RELEASE_NOTES", "Story Creator DX desktop release"),
        "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": {
            "linux-x86_64": {
                "url": f"https://github.com/{repository}/releases/download/{tag}/story-creator-linux-x86_64",
                "signature": signature,
            }
        },
    }
    pathlib.Path(output).write_text(
        json.dumps(data, indent=2, ensure_ascii=False) + "\n"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
