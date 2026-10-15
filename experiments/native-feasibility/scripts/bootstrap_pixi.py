"""Download the pinned upstream arm64 Pixi release without global installation."""
import hashlib
import json
from pathlib import Path
import subprocess
import tarfile

root = Path(__file__).resolve().parents[1]
dest = root / ".local/tools"
dest.mkdir(parents=True, exist_ok=True)
version = "0.82.0"
asset = "pixi-aarch64-apple-darwin.tar.gz"
base = f"https://github.com/prefix-dev/pixi/releases/download/v{version}/"
for name in (asset, asset + ".sha256"):
    subprocess.run(["curl", "--fail", "--location", "--max-time", "180", "--output", str(dest / name), base + name], check=True)
actual = hashlib.sha256((dest / asset).read_bytes()).hexdigest()
expected = (dest / (asset + ".sha256")).read_text().split()[0]
if actual != expected:
    raise RuntimeError("Pixi release checksum mismatch")
with tarfile.open(dest / asset) as archive:
    archive.extractall(dest, filter="data")
subprocess.run([str(dest / "pixi"), "--version"], check=True)
subprocess.run(["file", str(dest / "pixi")], check=True)
(root / "evidence/pixi-bootstrap.json").write_text(json.dumps({"version": version, "url": base + asset, "sha256": actual, "archive_bytes": (dest / asset).stat().st_size, "binary_bytes": (dest / "pixi").stat().st_size}, indent=2) + "\n")
