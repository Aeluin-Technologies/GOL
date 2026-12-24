"""Check Rust scalar acceptance and exact encoding through Python pipes."""

import subprocess
import sys
from pathlib import Path


def main(probe: str) -> None:
    """Verify every frozen vector and the bounded probe framing."""
    for row in Path("interop/scalars.tsv").read_text(encoding="ascii").splitlines():
        codec, encoded, status = row.split("\t")
        payload = b"" if encoded == "-" else bytes.fromhex(encoded)
        result = subprocess.run(
            [probe, codec], input=payload, capture_output=True, timeout=10, check=False
        )
        expected = payload if status == "0" else b""
        if result.returncode != int(status) or result.stdout != expected or result.stderr:
            raise ValueError(f"scalar mismatch for {codec}")


if __name__ == "__main__":
    main(sys.argv[1])
