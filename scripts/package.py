#!/usr/bin/env python3
"""Packs each plugin (a folder with plugin.json) into <id>-<version>-<os>.zip in dist/.

    package.py <os> <cargo target dir> <dist dir>

The ZIP holds one folder, named after the plugin, with its plugin.json, its
program (built by cargo) and its files (icons, fonts, licences). Sources and
build files are left out. A <zip>.json beside it tells its checksum and size.
"""
import hashlib, json, os, sys, zipfile

SKIP_DIRS = {"src", "target", "tests", "__pycache__"}
SKIP_FILES = {"Cargo.toml", "Cargo.lock", "make-icons.py"}

def main():
    system, target, dist = sys.argv[1], sys.argv[2], sys.argv[3]
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    os.makedirs(dist, exist_ok=True)
    for name in sorted(os.listdir(root)):
        folder = os.path.join(root, name)
        manifest = os.path.join(folder, "plugin.json")
        if not os.path.isfile(manifest):
            continue
        m = json.load(open(manifest, encoding="utf-8"))
        version = m.get("version", "0")
        program = m["run"][0]
        exe = program + (".exe" if system == "windows" else "")
        built = os.path.join(target, "release", exe)
        if not os.path.isfile(built):
            sys.exit(f"{name}: {built} was not built")
        out = os.path.join(dist, f"{name}-{version}-{system}.zip")
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
            for here, dirs, files in os.walk(folder):
                dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
                for f in sorted(files):
                    if f in SKIP_FILES:
                        continue
                    path = os.path.join(here, f)
                    z.write(path, os.path.join(name, os.path.relpath(path, folder)).replace(os.sep, "/"))
            info = zipfile.ZipInfo(f"{name}/{exe}")
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o755 << 16
            z.writestr(info, open(built, "rb").read())
        data = open(out, "rb").read()
        meta = {"id": name, "system": system, "file": os.path.basename(out), "sha256": hashlib.sha256(data).hexdigest(), "size": len(data)}
        json.dump(meta, open(out + ".json", "w"), indent=2)
        print(f"{out}: {len(data)} bytes")

main()
