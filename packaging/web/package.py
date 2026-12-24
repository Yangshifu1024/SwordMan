"""Publish one matching shell, wasm-bindgen module and compressed game."""
import json
import gzip
import hashlib
from pathlib import Path
import shutil
import sys
import zipfile

src = Path(__file__).parent
stage = Path(sys.argv[1])
site = stage / "web"
site.mkdir()


def asset(name, data):
    fingerprint = hashlib.sha256(data).hexdigest()[:20]
    path = site / f"{fingerprint}.{name}"
    path.write_bytes(data)
    return path.name


wasm = (stage / "swordman_bg.wasm").read_bytes()
packed = gzip.compress(wasm, compresslevel=9, mtime=0)
chunk = 16 * 1024**2
parts = [asset("wasm.pack", packed[i:i + chunk]) for i in range(0, len(packed), chunk)]
names = {
    "GAME": json.dumps(parts),
    "MODULE": asset("js", (stage / "swordman.js").read_bytes()),
    "ICON": asset("png", Path("assets/icon.png").read_bytes()),
    "BYTES": str(len(packed)),
}
html = (src / "index.html").read_text()
for key, value in names.items():
    html = html.replace("@" + key + "@", value)
html = html.replace("@VERSION@", hashlib.sha256(html.encode()).hexdigest()[:20])
(site / "index.html").write_text(html)
# A separate lightweight entry point keeps network initialization and the
# offline game (including all embedded assets) out of each other's startup.
roster = (src / "online.html").read_text()
roster = roster.replace("@DAWN@", asset("png", Path("docs/ui/qingmo-dawn.png").read_bytes()))
roster = roster.replace("@ICON@", names["ICON"])
roster = roster.replace("@LINK@", asset("js", (stage / "online.js").read_bytes()))
roster = roster.replace("@WIRE@", asset("wasm", (stage / "online_bg.wasm").read_bytes()))
(site / "online.html").write_text(roster)
for name in ["sw.js", "OFL.txt", "_headers"]:
    shutil.copyfile(src / name, site / name)

if any(path.stat().st_size > 25 * 1024**2 for path in site.iterdir()):
    raise ValueError("Cloudflare static asset exceeds 25 MiB")
archive = Path("target/SwordMan-web.zip")
with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
    for path in sorted(site.iterdir()):
        # Already compressed. Store directly to avoid compressing twice.
        method = zipfile.ZIP_STORED if path.suffix == ".pack" else zipfile.ZIP_DEFLATED
        z.write(path, path.name, compress_type=method)
with zipfile.ZipFile(archive) as z:
    if z.testzip() or gzip.decompress(b"".join(z.read(path) for path in parts)) != wasm:
        raise ValueError("Invalid Web archive")
site.chmod(0o755)
for path in site.iterdir():
    path.chmod(0o644)
out = Path("target/web")
if out.exists():
    out.rename(stage / "previous")
site.rename(out)
print(f"WASM {len(wasm):,} bytes → {len(packed):,} over HTTP, ZIP {archive.stat().st_size:,}")
