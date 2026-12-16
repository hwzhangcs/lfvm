"""Build two independent offline packages, including an upgrade example."""
import hashlib
import json
from pathlib import Path
import subprocess
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

base = Path(__file__).resolve().parent
out = base / "dist"
out.mkdir(exist_ok=True)
for version, features in [("1.0.0", []), ("1.1.0", ["--features", "skip-comments"])]:
    subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown",
                    "--target-dir", "target", *features], check=True, cwd=base)
    code = (base / "target/wasm32-unknown-unknown/release/lfvm_ini.wasm").read_bytes()
    manifest = dict(id="demo.ini", name="INI 配置", version=version, extension="ini",
                    api_version=1, max_bytes=262144, sha256=hashlib.sha256(code).hexdigest())
    path = out / f"ini-{version}.lfvm-plugin"
    with ZipFile(path, "w") as archive:
        for name, data in [("manifest.json", json.dumps(manifest, ensure_ascii=False).encode()),
                           ("plugin.wasm", code), ("examples/a", (base / "A.ini").read_bytes()),
                           ("examples/b", (base / "B.ini").read_bytes())]:
            archive.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED)
    print(path.name, hashlib.sha256(path.read_bytes()).hexdigest())
