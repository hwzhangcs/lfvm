"""Run with Python 3 and the Rust wasm32-unknown-unknown target installed."""
import hashlib
import json
from pathlib import Path
import subprocess
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

base = Path(__file__).resolve().parent
out = base / "dist"
out.mkdir(exist_ok=True)
for ext, name, limit in [("tsv","TSV",10), ("docx","Word",20)]:
    features = ["--features","docx"] if ext == "docx" else []
    subprocess.run(["cargo","build","--locked","--release","--target","wasm32-unknown-unknown",
                    "--target-dir","target",*features], check=True,cwd=base)
    code = (base / "target/wasm32-unknown-unknown/release/lfvm_office.wasm").read_bytes()
    manifest = dict(id="office."+ext,name=name,extension=ext,version="1.0.0",api_version=1,
                    max_bytes=limit*1048576,sha256=hashlib.sha256(code).hexdigest())
    path = out / f"{ext}-1.0.0.lfvm-plugin"
    with ZipFile(path,"w") as archive:
        for key, data in [("manifest.json",json.dumps(manifest).encode()),("plugin.wasm",code),
                          ("examples/a",(base/f"examples/V1.{ext}").read_bytes()),
                          ("examples/b",(base/f"examples/V2.{ext}").read_bytes())]:
            archive.writestr(ZipInfo(key),data,compress_type=ZIP_DEFLATED)
    print(path.name,len(code),hashlib.sha256(path.read_bytes()).hexdigest())
