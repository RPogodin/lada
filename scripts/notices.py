"""Collect the licenses shipped by the locked dependencies from the Cargo cache."""
from pathlib import Path
import json
import subprocess

root = Path(__file__).resolve().parents[1]
metadata = json.loads(subprocess.check_output(
    ["cargo","metadata","--format-version","1","--locked","--offline"],cwd=root))
parts=["Lada · Third-party Rust components\n\nGenerated from Cargo.lock. "
       "Where available under MIT or Apache 2.0, the MIT option is included below.\n"]
for package in sorted(metadata["packages"],key=lambda p:p["name"]):
    folder=Path(package["manifest_path"]).parent
    if folder==root:
        continue
    parts.append(f"{package['name']} {package['version']}  ·  {package['license']}\n"
                 f"https://crates.io/crates/{package['name']}/{package['version']}\n")
    candidates=[folder/x for x in ["LICENSE-MIT","LICENSE","LICENSE.md","LICENSE.txt","COPYING"]]
    license_file=next((x for x in candidates if x.is_file()),None)
    if license_file:
        parts.append("\n".join(line.rstrip() for line in license_file.read_text().split("\n")))
    elif package["license"]=="Unlicense":
        parts.append("Unlicense — https://unlicense.org/\n")
    else:
        raise RuntimeError(f"No license file for {package['name']}")
    if (folder/"LICENSE-UNICODE").is_file():
        parts.append((folder/"LICENSE-UNICODE").read_text())
    parts.append("="*72)
(root/"docs/NOTICE.txt").write_text("\n".join(parts)+"\n")
