//! Keychain Generator: a plugin of Mendy CAD that makes a name keychain as a
//! part. Raised letters on a base plate that follows their outline, joined
//! into one piece, with a keyring tab and an optional border.
//!
//! The base is worked out on a fine grid (grown, joined and smoothed with a
//! distance transform) and traced into splines; the letters keep the font's
//! own curves.

pub mod raster;
pub mod text;

use raster::{dist, Grid, Mask, Pt};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The fonts that come with the plugin: (name in the list, file).
pub const FONTS: &[(&str, &str)] = &[
    ("Coiny", "Coiny-Regular.ttf"),
    ("Chewy", "Chewy-Regular.ttf"),
    ("Lilita One", "LilitaOne-Regular.ttf"),
    ("Bungee", "Bungee-Regular.ttf"),
    ("Pacifico", "Pacifico-Regular.ttf"),
    ("Rubik Mono One", "RubikMonoOne-Regular.ttf"),
];

#[derive(Clone, Debug)]
pub struct Keychain {
    pub text: String,
    pub font: String,
    pub font_file: String,
    pub size: f64,
    pub spacing: f64,
    pub line_spacing: f64,
    pub align: String,
    pub text_height: f64,
    pub base_height: f64,
    pub outline: f64,
    pub join_width: f64,
    pub join_blend: f64,
    pub smooth: f64,
    pub ring: bool,
    pub ring_hole: f64,
    pub ring_margin: f64,
    pub ring_angle: f64,
    pub ring_length: f64,
    pub border: bool,
    pub border_height: f64,
    pub border_offset: f64,
    pub plate_color: String,
    pub text_color: String,
    /// Only to be looked at (Mendy's dialog): a coarser grid, made sooner.
    pub preview: bool,
}

impl Default for Keychain {
    fn default() -> Self {
        Keychain {
            text: "MENDY".into(),
            font: "Coiny".into(),
            font_file: String::new(),
            size: 16.2,
            spacing: 3.0,
            line_spacing: 1.1,
            align: "Center".into(),
            text_height: 1.8,
            base_height: 2.5,
            outline: 3.0,
            join_width: 4.0,
            join_blend: 6.0,
            smooth: 0.0,
            ring: true,
            ring_hole: 4.0,
            ring_margin: 4.0,
            ring_angle: 0.0,
            ring_length: 5.0,
            border: false,
            border_height: 1.0,
            border_offset: 2.0,
            plate_color: "#e53935".into(),
            text_color: "#ffffff".into(),
            preview: false,
        }
    }
}

impl Keychain {
    /// From the inputs Mendy sends (ids as in plugin.json); missing ones keep their defaults.
    pub fn from_inputs(v: &Value) -> Result<Keychain, String> {
        let mut k = Keychain::default();
        let num = |id: &str, d: f64| v[id].as_f64().unwrap_or(d);
        let text = |id: &str, d: &str| v[id].as_str().map(str::to_string).unwrap_or_else(|| d.to_string());
        let flag = |id: &str, d: bool| v[id].as_bool().unwrap_or(d);
        k.text = text("text", &k.text);
        k.font = text("font", &k.font);
        k.font_file = text("font_file", "");
        k.size = num("size", k.size);
        k.spacing = num("spacing", k.spacing);
        k.line_spacing = num("line_spacing", k.line_spacing);
        k.align = text("align", &k.align);
        k.text_height = num("text_height", k.text_height);
        k.base_height = num("base_height", k.base_height);
        k.outline = num("outline", k.outline);
        k.join_width = num("join_width", k.join_width);
        k.join_blend = num("join_blend", k.join_blend);
        k.smooth = num("smooth", k.smooth);
        k.ring = flag("ring", k.ring);
        k.ring_hole = num("ring_hole", k.ring_hole);
        k.ring_margin = num("ring_margin", k.ring_margin);
        k.ring_angle = num("ring_angle", k.ring_angle);
        k.ring_length = num("ring_length", k.ring_length);
        k.border = flag("border", k.border);
        k.border_height = num("border_height", k.border_height);
        k.border_offset = num("border_offset", k.border_offset);
        k.plate_color = text("plate_color", &k.plate_color);
        k.text_color = text("text_color", &k.text_color);
        k.check()?;
        Ok(k)
    }

    fn check(&self) -> Result<(), String> {
        if self.text.trim().is_empty() {
            return Err("Type the text of the keychain.".into());
        }
        if !(self.size >= 2.0 && self.size <= 200.0) {
            return Err("The text size must be between 2 and 200 mm.".into());
        }
        if !(self.text_height > 0.0 && self.base_height > 0.0) {
            return Err("The text and the base must be more than 0 mm high.".into());
        }
        if !(self.outline >= 0.5) {
            return Err("The outline offset must be at least 0.5 mm.".into());
        }
        if self.ring && !(self.ring_hole > 0.5 && self.ring_margin > 0.5) {
            return Err("The keyring hole and the material around it must be more than 0.5 mm.".into());
        }
        if self.border && !(self.border_offset > 0.2 && self.border_height > 0.0) {
            return Err("The border must be wider than 0.2 mm and more than 0 mm high.".into());
        }
        if self.line_spacing <= 0.0 {
            return Err("The line spacing must be more than 0.".into());
        }
        if rgb(&self.plate_color).is_none() || rgb(&self.text_color).is_none() {
            return Err("A color must be like #ff0000.".into());
        }
        Ok(())
    }

    /// The font file to use.
    fn font_path(&self, plugin_dir: &Path) -> Result<PathBuf, String> {
        if self.font == "Font file" || FONTS.iter().all(|f| f.0 != self.font) {
            if self.font_file.trim().is_empty() {
                return Err(format!("The font {} was not found.", self.font));
            }
            return Ok(PathBuf::from(self.font_file.trim()));
        }
        let file = FONTS.iter().find(|f| f.0 == self.font).unwrap().1;
        Ok(plugin_dir.join("fonts").join(file))
    }
}

fn rgb(s: &str) -> Option<[f64; 3]> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some([(n >> 16 & 255) as f64 / 255.0, (n >> 8 & 255) as f64 / 255.0, (n & 255) as f64 / 255.0])
}

fn round(p: Pt) -> Pt {
    [(p[0] * 1e4).round() / 1e4, (p[1] * 1e4).round() / 1e4]
}

/// The part: its name and the steps (Mendy's modelling commands) that make it.
pub struct Part {
    pub name: String,
    pub steps: Vec<Value>,
    pub notes: Vec<String>,
}

fn step(tool: &str, args: Value) -> Value {
    json!({ "tool": tool, "args": args })
}

/// Loose islands joined into one piece: bridges along a minimum spanning
/// tree, then the gaps blended shut where the new material spans two islands.
fn fuse(g: &Grid, m: &Mask, width: f64, blend: f64) -> Mask {
    let filled = g.fill_holes(m);
    let islands = g.pieces(&filled);
    if islands.len() < 2 {
        return filled;
    }
    let edges: Vec<Vec<Pt>> = islands
        .iter()
        .map(|p| {
            let e = g.edge_points(&filled, p);
            let stride = (e.len() / 300).max(1);
            e.into_iter().step_by(stride).collect()
        })
        .collect();
    let n = islands.len();
    let mut pair = vec![vec![(f64::MAX, [0.0; 2], [0.0; 2]); n]; n];
    for a in 0..n {
        for b in a + 1..n {
            let mut best = (f64::MAX, [0.0; 2], [0.0; 2]);
            for p in &edges[a] {
                for q in &edges[b] {
                    let d = dist(*p, *q);
                    if d < best.0 {
                        best = (d, *p, *q);
                    }
                }
            }
            pair[a][b] = best;
            pair[b][a] = (best.0, best.2, best.1);
        }
    }
    // Prim.
    let mut inside = vec![false; n];
    inside[0] = true;
    let mut bridges = vec![];
    for _ in 1..n {
        let mut best: Option<(usize, usize)> = None;
        for a in (0..n).filter(|&a| inside[a]) {
            for b in (0..n).filter(|&b| !inside[b]) {
                if best.is_none_or(|(x, y)| pair[a][b].0 < pair[x][y].0) {
                    best = Some((a, b));
                }
            }
        }
        let (a, b) = best.unwrap();
        inside[b] = true;
        bridges.push(pair[a][b]);
    }
    let mut core = filled.clone();
    for (_, p, q) in &bridges {
        g.band(&mut core, *p, *q, width.max(0.4));
    }
    let mut core = g.fill_holes(&core);
    if blend > 0.0 {
        let gap = bridges.iter().map(|b| b.0).fold(0.0, f64::max);
        let r = gap / 2.0 + blend.min(gap);
        let closed = g.close(&core, r);
        // Only the new material that spans two islands: the notches between
        // letters elsewhere stay as they were.
        let mut label = vec![usize::MAX; filled.len()];
        for (i, p) in islands.iter().enumerate() {
            for &k in p {
                label[k] = i;
            }
        }
        let added: Mask = closed.iter().zip(&filled).map(|(c, f)| *c && !*f).collect();
        let w = g.w as i64;
        for piece in g.pieces(&added) {
            let mut touched = std::collections::BTreeSet::new();
            for &k in &piece {
                let (i, j) = ((k % g.w) as i64, (k / g.w) as i64);
                for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (a, b) = (i + di, j + dj);
                    if a >= 0 && b >= 0 && a < w && b < g.h as i64 {
                        let l = label[(b * w + a) as usize];
                        if l != usize::MAX {
                            touched.insert(l);
                        }
                    }
                }
                if touched.len() >= 2 {
                    break;
                }
            }
            if touched.len() >= 2 {
                for k in piece {
                    core[k] = true;
                }
            }
        }
        core = g.fill_holes(&core);
    }
    core
}

/// Closed splines along the outlines of a shape.
fn outline_entities(g: &Grid, m: &Mask) -> Vec<Value> {
    g.trace(m)
        .into_iter()
        .filter(|r| raster::perimeter(r) > 4.0 * g.cell)
        .map(|r| {
            let total = raster::perimeter(&r);
            let spacing = (total / 400.0).clamp(0.5, 2.0);
            // Fewer points where it runs nearly straight (within 0.04 mm):
            // Mendy builds a spline of fewer points much sooner.
            let pts: Vec<Pt> = raster::thin_ring(&raster::smooth_ring(&r, spacing, 2), 0.04, 6).into_iter().map(round).collect();
            json!({ "type": "spline", "points": pts, "closed": true })
        })
        .collect()
}

/// The steps that make the keychain.
pub fn generate(k: &Keychain, plugin_dir: &Path) -> Result<Part, String> {
    let path = k.font_path(plugin_dir)?;
    let data = std::fs::read(&path).map_err(|e| format!("The font {} could not be read: {e}", path.display()))?;
    let face = ttf_parser::Face::parse(&data, 0).map_err(|e| format!("{} is not a font that can be read: {e}", path.display()))?;

    // The lines, laid out one under another.
    let mut lines: Vec<text::Line> = k.text.lines().filter(|l| !l.trim().is_empty()).map(|l| text::layout(&face, l.trim_end(), k.size, k.spacing)).collect();
    lines.retain(|l| !l.contours.is_empty());
    if lines.is_empty() {
        return Err(format!("The font has none of the letters of \"{}\".", k.text.trim()));
    }
    let widest = lines.iter().map(|l| l.width).fold(0.0, f64::max);
    let pitch = k.size * k.line_spacing;
    let top = (lines.len() - 1) as f64 * pitch / 2.0;
    let mut contours: Vec<text::Contour> = vec![];
    let mut silhouettes: Vec<Vec<Vec<Pt>>> = vec![];
    for (i, l) in lines.iter().enumerate() {
        let x = match k.align.as_str() {
            "Left" => (l.width - widest) / 2.0,
            "Right" => (widest - l.width) / 2.0,
            _ => 0.0,
        };
        let d = [x, top - i as f64 * pitch];
        contours.extend(l.contours.iter().map(|c| text::moved(c, d)));
        silhouettes.push(l.silhouettes.iter().map(|p| p.iter().map(|q| [q[0] + d[0], q[1] + d[1]]).collect()).collect());
    }

    // The grid over everything the base may reach.
    let pts: Vec<Pt> = silhouettes.iter().flatten().flatten().copied().collect();
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in &pts {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    let r_outer = (k.ring_margin + k.ring_hole) / 2.0;
    let pad = k.outline + if k.border { k.border_offset } else { 0.0 } + if k.ring { k.ring_length + 2.0 * r_outer } else { 0.0 } + 3.0;
    let g = if k.preview { Grid::over(lo, hi, pad, 0.1, 0.4e6) } else { Grid::over(lo, hi, pad, 0.05, 3.0e6) };

    // Each line on its own, then the lines together.
    let mut all = g.empty();
    for s in &silhouettes {
        let mut m = g.empty();
        g.fill(&mut m, s);
        let mut line = fuse(&g, &g.dilate(&m, k.outline), k.join_width, k.join_blend);
        if k.smooth > 0.0 {
            let closed = g.close(&line, k.smooth);
            line = g.fill_holes(&line.iter().zip(&closed).map(|(a, b)| *a || *b).collect());
        }
        for (a, b) in all.iter_mut().zip(&line) {
            *a |= *b;
        }
    }
    let core = fuse(&g, &all, k.join_width, k.join_blend);
    let plate = if k.border { g.fill_holes(&g.dilate(&core, k.border_offset)) } else { core.clone() };

    // The keyring tab, where a ray from the middle leaves the plate.
    let mut solid = plate.clone();
    let mut hole = None;
    if k.ring {
        let (blo, bhi) = g.bounds(&plate).ok_or("The base came out empty.")?;
        let o = [(blo[0] + bhi[0]) / 2.0, (blo[1] + bhi[1]) / 2.0];
        let a = k.ring_angle.to_radians();
        let dir = [-a.cos(), a.sin()];
        let reach = dist(blo, bhi);
        let mut t_exit = 0.0;
        let mut t = 0.0;
        while t < reach {
            if g.at(&plate, [o[0] + dir[0] * t, o[1] + dir[1] * t]) {
                t_exit = t;
            }
            t += g.cell / 2.0;
        }
        let edge = [o[0] + dir[0] * t_exit, o[1] + dir[1] * t_exit];
        let centre = [edge[0] + dir[0] * k.ring_length, edge[1] + dir[1] * k.ring_length];
        let tail = [edge[0] - dir[0] * (r_outer + 1.0), edge[1] - dir[1] * (r_outer + 1.0)];
        g.band(&mut solid, centre, tail, 2.0 * r_outer);
        solid = g.fill_holes(&solid);
        hole = Some(centre);
    }

    let mut steps = vec![];
    let mut base = outline_entities(&g, &solid);
    if let Some(c) = hole {
        base.push(json!({ "type": "circle", "center": round(c), "diameter": k.ring_hole }));
    }
    steps.push(step("create_sketch", json!({ "plane": "top", "entities": base, "name": "Base Sketch" })));
    steps.push(step("extrude", json!({ "sketch": "Base Sketch", "depth": k.base_height, "name": "Base" })));

    // The letters: the font's own curves, or traced when they overlap.
    let crossing = text::any_cross(&contours);
    let letters: Vec<Value> = if crossing {
        let all: Vec<Vec<Pt>> = contours.iter().map(|c| text::flatten(c, 10)).collect();
        let tg = if k.preview { Grid::over(lo, hi, 1.0, 0.05, 0.5e6) } else { Grid::over(lo, hi, 1.0, 0.02, 4.0e6) };
        let mut m = tg.empty();
        tg.fill(&mut m, &all);
        tg.trace(&m)
            .into_iter()
            .filter(|r| raster::perimeter(r) > 4.0 * tg.cell)
            .map(|r| {
                let pts: Vec<Pt> = raster::simplify_ring(&raster::smooth_ring(&r, tg.cell, 1), 0.01).into_iter().map(round).collect();
                json!({ "type": "polyline", "points": pts, "closed": true })
            })
            .collect()
    } else {
        contours.iter().flat_map(text::entities).collect()
    };
    steps.push(step("create_sketch", json!({ "plane": "top", "entities": letters, "name": "Text Sketch" })));
    steps.push(step("extrude", json!({ "sketch": "Text Sketch", "depth": k.text_height, "start_offset": k.base_height, "merge": false, "name": "Text" })));

    if k.border {
        let ring: Mask = plate.iter().zip(&core).map(|(p, c)| *p && !*c).collect();
        steps.push(step("create_sketch", json!({ "plane": "top", "entities": outline_entities(&g, &ring), "name": "Border Sketch" })));
        steps.push(step("extrude", json!({ "sketch": "Border Sketch", "depth": k.border_height, "start_offset": k.base_height, "merge": false, "name": "Border" })));
    }
    for s in ["Base Sketch", "Text Sketch", "Border Sketch"] {
        if s != "Border Sketch" || k.border {
            steps.push(step("show_feature", json!({ "name": s, "visible": false })));
        }
    }
    // The letters' color for everything, then the base's own.
    steps.push(step("set_appearance", json!({ "material": "PLA" })));
    steps.push(step("set_appearance", json!({ "color": rgb(&k.text_color).unwrap() })));
    steps.push(step("set_appearance", json!({ "color": rgb(&k.plate_color).unwrap(), "body": 0 })));

    let (blo, bhi) = g.bounds(&solid).unwrap_or(([0.0; 2], [0.0; 2]));
    let name = {
        let first: String = k.text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().chars().take(24).collect();
        format!("Keychain {first}")
    };
    let mut notes = vec![format!(
        "{} × {} × {} mm",
        fmt(bhi[0] - blo[0] + g.cell),
        fmt(bhi[1] - blo[1] + g.cell),
        fmt(k.base_height + k.text_height.max(if k.border { k.border_height } else { 0.0 }))
    )];
    if crossing {
        notes.push("the letters overlap, so they were traced".into());
    }
    Ok(Part { name, steps, notes })
}

fn fmt(v: f64) -> String {
    let s = format!("{v:.1}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Each point of a sketch entity moved by `d`.
fn shift(e: &mut Value, d: Pt) {
    let mv = |p: &mut Value| {
        if let (Some(x), Some(y)) = (p[0].as_f64(), p[1].as_f64()) {
            *p = json!(round([x + d[0], y + d[1]]));
        }
    };
    for k in ["from", "to", "center", "start", "end", "corner", "at"] {
        if e[k].is_array() {
            mv(&mut e[k]);
        }
    }
    if let Some(ps) = e["points"].as_array_mut() {
        ps.iter_mut().for_each(mv);
    }
}

/// The box around the entities of a sketch.
fn sketch_bounds(entities: &[Value]) -> Option<(Pt, Pt)> {
    let mut b: Option<(Pt, Pt)> = None;
    let mut add = |p: Pt, r: f64| {
        let (lo, hi) = b.get_or_insert(([p[0] - r, p[1] - r], [p[0] + r, p[1] + r]));
        *lo = [lo[0].min(p[0] - r), lo[1].min(p[1] - r)];
        *hi = [hi[0].max(p[0] + r), hi[1].max(p[1] + r)];
    };
    let pt = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?]);
    for e in entities {
        if let Some(c) = pt(&e["center"]) {
            add(c, e["diameter"].as_f64().unwrap_or(0.0) / 2.0);
        }
        for p in e["points"].as_array().into_iter().flatten().filter_map(pt) {
            add(p, 0.0);
        }
        for k in ["from", "to"] {
            if let Some(p) = pt(&e[k]) {
                add(p, 0.0);
            }
        }
    }
    b
}

/// Space between keychains laid out together, mm.
pub const GAP: f64 = 5.0;

/// Several keychains in one part, side by side in rows (two by two for
/// four), each its own bodies in its own colors: printed in one go.
pub fn generate_many(ks: &[Keychain], plugin_dir: &Path) -> Result<Part, String> {
    if ks.len() == 1 {
        return generate(&ks[0], plugin_dir);
    }
    let mut parts = vec![];
    for (i, k) in ks.iter().enumerate() {
        let p = generate(k, plugin_dir).map_err(|e| format!("Keychain {}: {e}", i + 1))?;
        let base = p.steps.iter().find(|s| s["tool"] == "create_sketch").and_then(|s| s["args"]["entities"].as_array()).and_then(|e| sketch_bounds(e)).ok_or("A base came out empty.")?;
        parts.push((p, base));
    }
    let cols = (ks.len() as f64).sqrt().ceil() as usize;
    let rows = ks.len().div_ceil(cols);
    let cw = parts.iter().map(|(_, (lo, hi))| hi[0] - lo[0]).fold(0.0, f64::max) + GAP;
    let ch = parts.iter().map(|(_, (lo, hi))| hi[1] - lo[1]).fold(0.0, f64::max) + GAP;
    let mut steps = vec![];
    let mut colors: Vec<(String, &String)> = vec![];
    let mut bodies = 0usize;
    let mut notes = vec![];
    for (i, ((p, (lo, hi)), k)) in parts.into_iter().zip(ks).enumerate() {
        let (r, c) = (i / cols, i % cols);
        // The middle of its cell, the first row on top.
        let at = [(c as f64 - (cols - 1) as f64 / 2.0) * cw, ((rows - 1) as f64 / 2.0 - r as f64) * ch];
        let d = [at[0] - (lo[0] + hi[0]) / 2.0, at[1] - (lo[1] + hi[1]) / 2.0];
        let tag = |n: &str| format!("{n} {}", i + 1);
        let mut first = true;
        for mut st in p.steps {
            let tool = st["tool"].as_str().unwrap_or_default().to_string();
            let a = &mut st["args"];
            match tool.as_str() {
                "create_sketch" => {
                    a["name"] = json!(tag(a["name"].as_str().unwrap_or("Sketch")));
                    for e in a["entities"].as_array_mut().into_iter().flatten() {
                        shift(e, d);
                    }
                }
                "extrude" => {
                    a["sketch"] = json!(tag(a["sketch"].as_str().unwrap_or_default()));
                    a["name"] = json!(tag(a["name"].as_str().unwrap_or("Extrude")));
                    if bodies > 0 {
                        a["merge"] = json!(false);
                    }
                    // The base first, then the letters and the border: by
                    // feature, as letters apart are bodies apart.
                    colors.push((a["name"].as_str().unwrap_or_default().to_string(), if first { &k.plate_color } else { &k.text_color }));
                    first = false;
                    bodies += 1;
                }
                "show_feature" => a["name"] = json!(tag(a["name"].as_str().unwrap_or_default())),
                // Colors are given at the end, a body at a time.
                "set_appearance" => continue,
                _ => {}
            }
            steps.push(st);
        }
        notes.push(p.name.trim_start_matches("Keychain ").to_string());
    }
    steps.push(step("set_appearance", json!({ "material": "PLA" })));
    if let Some(c) = rgb(&ks[0].text_color) {
        steps.push(step("set_appearance", json!({ "color": c })));
    }
    for (f, c) in colors {
        if let Some(c) = rgb(c) {
            steps.push(step("set_appearance", json!({ "color": c, "feature": f })));
        }
    }
    let size = format!("{} × {} mm", fmt(cols as f64 * cw - GAP), fmt(rows as f64 * ch - GAP));
    Ok(Part { name: format!("Keychains ({})", ks.len()), steps, notes: vec![size, notes.join(", ")] })
}

/// The answer to Mendy: the part, or what was wrong. With `"batch"` (a list
/// of inputs), all of those keychains in one part.
pub fn answer(request: &Value) -> Value {
    let dir = request["plugin_dir"].as_str().map(PathBuf::from).or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))).unwrap_or_default();
    let preview = request["preview"].as_bool() == Some(true);
    let one = |v: &Value| Keychain::from_inputs(v).map(|k| Keychain { preview, ..k });
    let ks: Result<Vec<Keychain>, String> = match request["batch"].as_array().filter(|b| !b.is_empty()) {
        Some(b) => b.iter().enumerate().map(|(i, v)| one(v).map_err(|e| format!("Keychain {}: {e}", i + 1))).collect(),
        None => one(&request["inputs"]).map(|k| vec![k]),
    };
    match ks.and_then(|ks| generate_many(&ks, &dir)) {
        Ok(p) => json!({ "ok": true, "message": format!("{}. {}.", p.name, p.notes.join(", ")), "part": { "name": p.name, "steps": p.steps } }),
        Err(e) => json!({ "error": e }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    fn sketch<'a>(steps: &'a [Value], name: &str) -> &'a Vec<Value> {
        steps.iter().find(|s| s["tool"] == "create_sketch" && s["args"]["name"] == name).unwrap()["args"]["entities"].as_array().unwrap()
    }

    #[test]
    fn four_in_two_rows() {
        let a = answer(&json!({ "plugin_dir": here(), "batch": [{"text": "ANA"}, {"text": "BEN", "plate_color": "#1e88e5"}, {"text": "CY"}, {"text": "DAN"}] }));
        assert_eq!(a["ok"], true, "{a}");
        let steps = a["part"]["steps"].as_array().unwrap();
        let bases: Vec<(Pt, Pt)> = (1..=4).map(|i| sketch_bounds(sketch(steps, &format!("Base Sketch {i}"))).unwrap()).collect();
        // Two by two, none over another.
        assert!(bases[0].1[0] < bases[1].0[0] && bases[0].0[1] > bases[2].1[1]);
        assert!((bases[0].0[0] - bases[2].0[0]).abs() < 10.0);
        let ex: Vec<&Value> = steps.iter().filter(|s| s["tool"] == "extrude").collect();
        assert_eq!(ex.len(), 8);
        assert!(ex[1..].iter().all(|e| e["args"]["merge"] == false));
        let blue = steps.iter().find(|s| s["tool"] == "set_appearance" && s["args"]["feature"] == "Base 2").unwrap();
        assert!((blue["args"]["color"][2].as_f64().unwrap() - 0.898).abs() < 0.01);
    }

    #[test]
    fn mendy_in_every_font() {
        for (font, _) in FONTS {
            let k = Keychain { font: font.to_string(), ..Default::default() };
            let p = generate(&k, &here()).unwrap_or_else(|e| panic!("{font}: {e}"));
            let base = sketch(&p.steps, "Base Sketch");
            // One outline (the plate, in one piece) and the keyring hole.
            assert_eq!(base.iter().filter(|e| e["type"] == "spline").count(), 1, "{font}: {:?}", p.notes);
            assert_eq!(base.iter().filter(|e| e["type"] == "circle").count(), 1);
            assert!(!sketch(&p.steps, "Text Sketch").is_empty());
            println!("{font}: {} letters' entities, {}", sketch(&p.steps, "Text Sketch").len(), p.notes.join(", "));
        }
    }

    #[test]
    fn lines_far_apart_stay_one_piece() {
        let k = Keychain { text: "AB  CD\n\nEF".into(), line_spacing: 2.5, border: true, ..Default::default() };
        let p = generate(&k, &here()).unwrap();
        assert_eq!(sketch(&p.steps, "Base Sketch").iter().filter(|e| e["type"] == "spline").count(), 1);
        // The border: a ring, two outlines.
        assert_eq!(sketch(&p.steps, "Border Sketch").len(), 2);
    }

    #[test]
    fn letters_close_up() {
        // Each entity ends where the next begins, within each outline.
        let k = Keychain::default();
        let face_data = std::fs::read(here().join("fonts/Coiny-Regular.ttf")).unwrap();
        let face = ttf_parser::Face::parse(&face_data, 0).unwrap();
        let l = text::layout(&face, &k.text, k.size, k.spacing);
        assert!(l.width > 50.0 && l.width < 120.0, "{}", l.width);
        for c in &l.contours {
            let e = text::entities(c);
            let p = |v: &Value| [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()];
            let ends = |v: &Value| match v["type"].as_str().unwrap() {
                "line" => Some((p(&v["from"]), p(&v["to"]))),
                "spline" if v["closed"] != true => {
                    let a = v["points"].as_array().unwrap();
                    Some((p(&a[0]), p(a.last().unwrap())))
                }
                _ => None,
            };
            if e.len() > 1 {
                for i in 0..e.len() {
                    let (_, b) = ends(&e[i]).unwrap();
                    let (a, _) = ends(&e[(i + 1) % e.len()]).unwrap();
                    assert!(dist(a, b) < 1e-3, "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn wrong_inputs() {
        assert!(answer(&json!({ "inputs": { "text": "  " } }))["error"].is_string());
        assert!(answer(&json!({ "inputs": { "font": "Font file" } }))["error"].is_string());
        assert!(answer(&json!({ "inputs": { "plate_color": "red" } }))["error"].is_string());
        let a = answer(&json!({ "inputs": {}, "plugin_dir": here() }));
        assert!(a["part"]["steps"].is_array(), "{a}");
    }
}
