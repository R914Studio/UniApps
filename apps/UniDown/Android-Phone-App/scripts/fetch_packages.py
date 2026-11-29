"""Fetches UNIDOWN's pure-Python packages for the Android app's Python 3.13.

Usage: python fetch_packages.py <requirements.txt> <output dir>

Works with any Python 3 on the PC: pip only downloads universal
(py3-none-any) wheels for Python 3.13 and this script unpacks them, so
nothing is installed. The list is the iPad app's (requirements-ios.txt), plus
the yt-dlp-ejs version that yt-dlp asks for.
"""

import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile

req, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
names = [l.strip() for l in req.read_text().splitlines() if l.strip() and not l.startswith("#")]


def download(specs, dest):
    subprocess.run(
        [sys.executable, "-m", "pip", "download", "--disable-pip-version-check", "--quiet",
         "--only-binary=:all:", "--platform", "any", "--python-version", "3.13",
         "--implementation", "py", "-d", str(dest), *specs],
        check=True,
    )


with tempfile.TemporaryDirectory() as tmp:
    wheels = pathlib.Path(tmp)
    download(names, wheels)
    ytdlp = next(wheels.glob("yt_dlp-*.whl"))
    with zipfile.ZipFile(ytdlp) as z:
        meta = next(n for n in z.namelist() if n.endswith(".dist-info/METADATA"))
        m = re.search(r"^Requires-Dist: yt-dlp-ejs *([^;\n]*)", z.read(meta).decode(), re.M)
    download(["yt-dlp-ejs" + (m.group(1).replace(" ", "") if m else "")], wheels)

    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    for w in sorted(wheels.glob("*.whl")):
        with zipfile.ZipFile(w) as z:
            z.extractall(out)
        print("  ", w.name)
for junk in list(out.glob("bin")) + list(out.glob("*.data")) + list(out.rglob("__pycache__")):
    shutil.rmtree(junk, ignore_errors=True)
