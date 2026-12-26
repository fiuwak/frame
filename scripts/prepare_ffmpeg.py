"""Fetch the Windows x64 build used by Frame Recorder 0.7.0. Python 3.9+."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import tempfile
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
NAME = "ffmpeg-9.1-essentials_build.zip"
URLS = (
    "https://www.gyan.dev/ffmpeg/builds/packages/" + NAME,
    "https://github.com/GyanD/codexffmpeg/releases/download/9.1/" + NAME,
)
ZIP_HASH = "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd"
EXE_HASH = "ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07"


def verify(path, expected):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    if digest.hexdigest() != expected:
        raise ValueError(f"SHA-256 mismatch: {path}")


def download(path):
    for url in URLS:
        try:
            with urllib.request.urlopen(url, timeout=90) as response, path.open("wb") as dst:
                shutil.copyfileobj(response, dst)
            verify(path, ZIP_HASH)
            return
        except (OSError, ValueError) as exc:
            print(url, exc)
    raise SystemExit("Download failed. Use --archive with the original " + NAME)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, help="Use a local Gyan ZIP")
    args = parser.parse_args()
    dest = ROOT / "dist" / "ffmpeg.exe"
    dest.parent.mkdir(exist_ok=True)
    if dest.exists():
        verify(dest, EXE_HASH)
    else:
        with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
            archive = args.archive or Path(tmp) / NAME
            if args.archive:
                verify(archive, ZIP_HASH)
            else:
                download(archive)
            exe = Path(tmp) / dest.name
            with zipfile.ZipFile(archive) as z, z.open(NAME[:-4] + "/bin/ffmpeg.exe") as src, exe.open("wb") as out:
                shutil.copyfileobj(src, out)
            verify(exe, EXE_HASH)
            os.replace(exe, dest)
    print("Verified", dest)


if __name__ == "__main__":
    main()
