#!/usr/bin/env python3
"""Writes dist/index.json, the catalog Mendy CAD reads, from the plugins'
plugin.json and the ZIPs package.py made (their .json files), and copies
each plugin's icon to dist/<id>.png.

    index.py <dist dir>

Links in it are relative: Mendy finds them beside the index (on the release).
"""
import glob, json, os, shutil, sys

dist = sys.argv[1]
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
built = {}
for f in glob.glob(os.path.join(dist, "*.zip.json")):
    meta = json.load(open(f))
    built.setdefault(meta["id"], {})[meta["system"]] = {"url": meta["file"], "sha256": meta["sha256"], "size": meta["size"]}
plugins = []
for name in sorted(built):
    m = json.load(open(os.path.join(root, name, "plugin.json"), encoding="utf-8"))
    entry = {
        "id": name,
        "name": m["name"],
        "version": m.get("version", ""),
        "author": m.get("author", ""),
        "about": m.get("about", ""),
        "min_mendy": m.get("min_mendy", ""),
        "downloads": built[name],
    }
    icon = m.get("icon", "")
    if icon and os.path.isfile(os.path.join(root, name, icon)):
        shutil.copy(os.path.join(root, name, icon), os.path.join(dist, f"{name}.png"))
        entry["icon"] = f"{name}.png"
    plugins.append(entry)
json.dump({"version": 1, "plugins": plugins}, open(os.path.join(dist, "index.json"), "w", encoding="utf-8"), indent=2, ensure_ascii=False)
print(json.dumps(plugins, indent=2, ensure_ascii=False))
