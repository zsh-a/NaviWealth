# /// script
# requires-python = ">=3.11"
# dependencies = ["PyNaCl==1.6.2"]
# ///
"""Pass a converted, synthetic NWBK 2 export to the actual app restore path."""

import os
from pathlib import Path
import runpy
import subprocess
import tempfile

from nacl.exceptions import CryptoError


ROOT = Path(__file__).resolve().parents[2]
SOURCE = Path(__file__).parent / "fixtures/synthetic-0.31.72.nwbk"
PASSWORD = b"synthetic baseline"


def main():
    convert = runpy.run_path(str(ROOT / "tool/convert-backup.py"))["convert"]
    original = SOURCE.read_bytes()
    changed = original[:-1] + bytes([original[-1] ^ 1])
    for data, password in [(changed, PASSWORD), (original, b"wrong password")]:
        try:
            convert(data, password)
        except CryptoError:
            continue
        raise AssertionError("converter accepted an unauthenticated export")

    converted, _ = convert(original, PASSWORD)
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "converted.nwbk"
        path.write_bytes(converted)
        subprocess.run(
            ["cargo", "test", "--locked", "--lib", "restore_converted_03172", "--", "--ignored"],
            cwd=ROOT / "apps/nsh-client",
            env=dict(os.environ, NW_CONVERTED_BACKUP=str(path)),
            check=True,
        )


if __name__ == "__main__":
    main()
