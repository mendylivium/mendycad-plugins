# Mendy CAD plugins

Plugins for [Mendy CAD](https://github.com/mendylivium/MendyCAD) that are not in its installer.
Mendy CAD lists them under **Options ▸ Plugins ▸ Available**, where they can be searched and installed.
They are installed into the user's plugin folder.

| Plugin | What it makes |
| --- | --- |
| [Keychain Generator](keychain-generator) | Name keychains to 3D print. The letters stand raised on a base that follows them, in one piece, with a key ring and an optional border. The base and the letters are separate bodies, each with its own color. |
| [Routing](routing) | Pipes between the ports of an assembly, with elbows, flanges, valves, tees, reducers, saddle clamps, gaskets and bolts in ISO and ASME sizes. A route is a feature that follows the equipment it is connected to. Glued PVC-U is included, and you can keep your own range file with your order references. Routes belong to a network, so each network can have its own view and sheet. With a library of parts to drag onto ports or, valves, tees and flanges, into the pipe of a route, an interference check and a cut list. |

## How the catalog is made

The **Catalog** workflow runs on every push to `main`:

1. It builds each plugin for Linux and Windows.
2. It packs each one into `<id>-<version>-<system>.zip`, using `scripts/package.py`. The ZIP holds one folder: `plugin.json`, the program, and the plugin's own files (icons, fonts and licences).
3. It writes `index.json`, the catalog, with each ZIP's SHA-256 checksum and size, using `scripts/index.py`.
4. It uploads everything to the [`catalog` release](../../releases/tag/catalog).

Mendy CAD reads
`https://github.com/mendylivium/mendycad-plugins/releases/download/catalog/index.json`.
It downloads the ZIP for its system, checks the checksum, and unpacks it into the plugin folder.
To try a catalog of your own, set `MENDY_PLUGIN_INDEX` to its URL or file path.

```json
{
  "version": 1,
  "plugins": [
    {
      "id": "keychain-generator",
      "name": "Keychain Generator",
      "version": "1.0.0",
      "author": "Mendy CAD",
      "about": "…",
      "min_mendy": "0.8.8",
      "icon": "keychain-generator.png",
      "downloads": {
        "linux":   { "url": "keychain-generator-1.0.0-linux.zip",   "sha256": "…", "size": 802766 },
        "windows": { "url": "keychain-generator-1.0.0-windows.zip", "sha256": "…", "size": 812345 }
      }
    }
  ]
}
```

Relative links are resolved against the folder that holds `index.json`.

## Adding a plugin

1. Make a folder at the top of the repository. Its name is the plugin's id.
2. In that folder, add a `plugin.json` and the program's crate. Add the crate to `members` in `Cargo.toml`.
3. `run[0]` in `plugin.json` must be the name of the binary that cargo builds.
4. Raise `version` in `plugin.json` when the plugin changes. Mendy offers **Update** when the catalog has a newer version than the one installed.

The plugin protocol is described in Mendy CAD's
[examples/plugins/README.md](https://github.com/mendylivium/MendyCAD/blob/master/examples/plugins/README.md).
It covers the request and answer, inputs (number, choice, tiles, groups, text, file and color), and parts made from modelling steps.

## Licences

The code is MIT. Fonts keep their own licences, which sit beside them: the SIL Open Font License or Apache 2.0.
