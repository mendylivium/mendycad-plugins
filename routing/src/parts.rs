//! The parts of a route, as modelling steps for Mendy, with their ports.

pub mod glued;
pub mod saddle;

use crate::path::{V, beside, cross, turned};
use crate::sizes::{Flange, Pipe, Standard};
use crate::words;
use serde_json::{Value, json};

/// Steel, kg per mm³.
const STEEL: f64 = 7.85e-6;
/// The raised face of a flange.
const RAISED: f64 = 2.0;
/// The round of an outer edge.
const EDGE: f64 = 1.5;
const DARK: V = [0.3, 0.32, 0.35];
const STEM: V = [0.72, 0.73, 0.75];
const RED: V = [0.75, 0.12, 0.1];
/// Gaskets: of rubber between plastic collars, of fibre between steel.
const RUBBER: V = [0.09, 0.09, 0.1];
const FIBRE: V = [0.13, 0.42, 0.33];

pub fn round(x: f64) -> f64 {
    (x * 1e4).round() / 1e4 + 0.0
}

/// Which of its own axes a part lies along.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Along {
    X,
    Z,
    /// Along X, and what is beside it is up its Y.
    Up,
}

#[derive(Clone, Debug)]
pub struct Port {
    pub name: &'static str,
    pub at: V,
    pub out: V,
    pub size: &'static str,
    /// "pipe": a pipe is welded to it; "flange": a flange is bolted to it.
    pub kind: &'static str,
    /// What the bolts go through behind the face of a flange; 0: as thick as
    /// flanges of its size are.
    pub thick: f64,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub steps: Vec<Value>,
    pub ports: Vec<Port>,
    pub along: Along,
    /// From where it begins to where the next one does.
    pub length: f64,
    /// The shop's code for it in the range: empty if none was filled in,
    /// and none at all for what is not in a range.
    pub code: Option<&'static str>,
}

impl Part {
    /// This far along it, in its own axes.
    pub fn along(&self, l: f64) -> V {
        if matches!(self.along, Along::Z) { [0.0, 0.0, l] } else { [l, 0.0, 0.0] }
    }
}

/// A part in the assembly.
#[derive(Clone, Debug)]
pub struct Placed {
    pub tag: String,
    pub part: Part,
    pub at: V,
    pub u: V,
    pub side: V,
    /// The cut length of a pipe, and its mass.
    pub cut: Option<(f64, f64)>,
    /// The color of the route, over that of the part.
    pub color: Option<V>,
    /// The size as it is written on the drawing beside a pipe.
    pub size: String,
}

impl Placed {
    pub fn new(tag: impl Into<String>, part: Part, at: V, u: V, side: V) -> Placed {
        Placed { tag: tag.into(), part, at, u, side, cut: None, color: None, size: String::new() }
    }

    /// Its X and Z in the assembly.
    fn axes(&self) -> (V, V) {
        match self.part.along {
            Along::Z => (self.side, self.u),
            Along::X => (self.u, self.side),
            Along::Up => (self.u, cross(self.u, self.side)),
        }
    }

    /// From the part's own axes to the assembly's.
    pub fn turn(&self, v: V) -> V {
        let (x, z) = self.axes();
        let y = cross(z, x);
        [0, 1, 2].map(|i| v[0] * x[i] + v[1] * y[i] + v[2] * z[i])
    }

    /// Where a port of it is, and which way it faces.
    #[cfg(test)]
    pub fn port(&self, name: &str) -> (V, V) {
        let p = self.part.ports.iter().find(|p| p.name == name).unwrap();
        (crate::path::add(self.at, self.turn(p.at), 1.0), self.turn(p.out))
    }

    /// As a step for Mendy, named in this language, in this network if one
    /// is given ("" takes it out of the one it was in).
    pub fn step(&self, language: &str, group: Option<&str>) -> Value {
        let (x, z) = self.axes();
        let list = |v: V| json!(v.map(|c| (c * 1e9).round() / 1e9 + 0.0));
        let ports: Vec<Value> = self.part.ports.iter().map(|p| json!({"name": p.name, "at": p.at.map(round), "direction": p.out, "size": p.size, "kind": p.kind, "depth": round(p.thick)})).collect();
        let name = words::name(&self.part.name, language);
        let mut args = json!({"tag": self.tag, "name": name, "steps": self.part.steps, "ports": ports, "position": list(self.at), "z_axis": list(z), "x_axis": list(x), "color": self.color});
        let mut properties = json!({});
        // One article, one code: that is the part number, and the name
        // tells what it is.
        if let Some(c) = self.part.code.filter(|c| !c.is_empty()) {
            (properties["PartNo"], properties["Description"]) = (json!(c), json!(name));
        }
        if let Some((l, _)) = self.cut {
            // Along the way of the flow, for labels and lengths on drawings.
            args["run"] = json!([[0.0, 0.0, 0.0], self.part.along(round(l))]);
            (properties["Size"], properties["Length"]) = (json!(self.size), json!(format!("{}", (l * 10.0).round() / 10.0)));
        }
        if properties.as_object().is_some_and(|p| !p.is_empty()) {
            args["properties"] = properties;
        }
        if let Some(g) = group {
            args["group"] = json!(g);
        }
        json!({"tool": "make_component", "args": args})
    }
}

fn circle(center: [f64; 2], d: f64) -> Value {
    json!({"type": "circle", "center": center.map(round), "diameter": round(d)})
}

fn cylinder(base: V, axis: &str, d: f64, height: f64, cut: bool) -> Value {
    json!({"tool": "cylinder", "args": {"base": base.map(round), "axis": axis, "diameter": round(d), "height": round(height), "cut": cut}})
}

pub fn color(rgb: V) -> Value {
    json!({"tool": "set_appearance", "args": {"color": rgb}})
}

pub fn pipe(p: &Pipe, length: f64) -> Part {
    let mut steps = vec![
        json!({"tool": "create_sketch", "args": {"plane": "front", "name": "Section", "entities": [circle([0.0; 2], p.od()), circle([0.0; 2], p.bore())]}}),
        json!({"tool": "extrude", "args": {"sketch": "Section", "depth": round(length), "name": "Pipe"}}),
    ];
    if p.glue().is_some() {
        glued::paint_pipe(&mut steps);
    }
    Part {
        name: format!("Pipe {} L{}", p.full(), round((length * 100.0).round() / 100.0)),
        steps,
        ports: vec![],
        along: Along::Z,
        length,
        code: p.code("pipe", ""),
    }
}

pub fn mass(p: &Pipe, length: f64) -> f64 {
    std::f64::consts::PI * (p.od() - p.wall()) * p.wall() * length * p.glue().map_or(STEEL, |g| g.density)
}

/// From the origin along +Z, bending toward +X.
pub fn elbow(p: &Pipe, radius: f64, angle: f64) -> Part {
    let r = round(radius);
    let (s, c) = angle.to_radians().sin_cos();
    Part {
        name: format!("Elbow {} {}° R{r}", p.full(), round((angle * 100.0).round() / 100.0)),
        steps: vec![
            json!({"tool": "create_sketch", "args": {"plane": "front", "name": "Section", "entities": [circle([0.0; 2], p.od()), circle([0.0; 2], p.bore()),
                {"type": "line", "from": [r, -r], "to": [r, r], "construction": true}]}}),
            json!({"tool": "revolve", "args": {"sketch": "Section", "angle_deg": round(angle), "name": "Elbow"}}),
        ],
        ports: vec![
            Port { name: "in", at: [0.0; 3], out: [0.0, 0.0, -1.0], size: p.label(), kind: "pipe", thick: 0.0 },
            Port { name: "out", at: [r * (1.0 - c), 0.0, r * s], out: [s, 0.0, c], size: p.label(), kind: "pipe", thick: 0.0 },
        ],
        along: Along::Z,
        length: r * (angle.to_radians() / 2.0).tan(),
        code: None,
    }
}

/// A piece of an outline, from where the one before it ends.
#[derive(Clone, Copy)]
enum Seg {
    Line([f64; 2]),
    /// Round this center, less than half a turn.
    Arc([f64; 2], [f64; 2]),
}

struct Outline {
    start: [f64; 2],
    segs: Vec<Seg>,
}

/// A closed outline through corners (x, y, radius).
fn rounded(corners: &[[f64; 3]]) -> Outline {
    let n = corners.len();
    let at = |k: usize| [corners[k % n][0], corners[k % n][1]];
    let far = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    // How much of its sides each corner takes for a radius of 1.
    let reach: Vec<f64> = (0..n)
        .map(|k| {
            let (p, a, b) = (at(k), at(k + n - 1), at(k + 1));
            let (u, v) = ([(a[0] - p[0]) / far(a, p), (a[1] - p[1]) / far(a, p)], [(b[0] - p[0]) / far(b, p), (b[1] - p[1]) / far(b, p)]);
            let c = (u[0] * v[0] + u[1] * v[1]).clamp(-1.0, 1.0);
            if c < -0.9999 { 0.0 } else { ((1.0 + c) / (1.0 - c)).sqrt() }
        })
        .collect();
    // A corner gives way when a side is too short for it and the next.
    let radius = |k: usize| {
        let k = k % n;
        let (r, want) = (corners[k][2], corners[k][2] * reach[k]);
        let fits = [k + n - 1, k + 1].iter().map(|&j| far(at(k), at(j)) * 0.98 / (want + corners[j % n][2] * reach[j % n]).max(1e-9)).fold(1.0, f64::min);
        if reach[k] == 0.0 { 0.0 } else { r * fits }
    };
    let mut segs = vec![];
    let mut start = None;
    for k in 0..n {
        let (p, a, b, r) = (at(k), at(k + n - 1), at(k + 1), radius(k));
        let t = r * reach[k];
        let toward = |q: [f64; 2], l: f64| [p[0] + (q[0] - p[0]) * l / far(q, p), p[1] + (q[1] - p[1]) * l / far(q, p)];
        if r < 0.05 {
            segs.push(Seg::Line(p));
            start.get_or_insert(p);
            continue;
        }
        let (from, to) = (toward(a, t), toward(b, t));
        let mid = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
        let center = toward(mid, (r * r + t * t).sqrt());
        segs.push(Seg::Line(from));
        segs.push(Seg::Arc(center, to));
        start.get_or_insert(from);
    }
    let start = start.unwrap_or_default();
    // It begins where the first line, which closes it, ends.
    let first = segs.remove(0);
    segs.push(first);
    Outline { start, segs }
}

fn fine(p: [f64; 2]) -> [f64; 2] {
    p.map(|c| (c * 1e6).round() / 1e6 + 0.0)
}

/// Its lines and arcs in a sketch, each point put where `to` says.
fn drawn(o: &Outline, to: impl Fn([f64; 2]) -> [f64; 2]) -> Vec<Value> {
    let mut out = vec![];
    let mut from = to(o.start);
    for s in &o.segs {
        let end = match s {
            Seg::Line(p) | Seg::Arc(_, p) => to(*p),
        };
        if (from[0] - end[0]).hypot(from[1] - end[1]) < 1e-3 {
            continue;
        }
        out.push(match s {
            Seg::Line(_) => json!({"type": "line", "from": fine(from), "to": fine(end)}),
            Seg::Arc(c, _) => {
                let c = to(*c);
                let left = (from[0] - c[0]) * (end[1] - c[1]) - (from[1] - c[1]) * (end[0] - c[0]) > 0.0;
                let (a, b) = if left { (from, end) } else { (end, from) };
                json!({"type": "arc", "center": fine(c), "start": fine(a), "end": fine(b)})
            }
        });
        from = end;
    }
    out
}

/// What something is turned about: a line along X at this height, or one
/// along Y at this x.
#[derive(Clone, Copy)]
enum Axis {
    X(f64),
    Y(f64),
}

/// Turned from a closed outline of (along the axis, radius).
fn turn(name: &str, axis: Axis, o: &Outline, cut: bool) -> [Value; 2] {
    let mut all = drawn(o, |[a, r]| match axis {
        Axis::X(y) => [a, y + r],
        Axis::Y(x) => [x + r, a],
    });
    let to = match axis {
        Axis::X(y) => [[0.0, y], [10.0, y]],
        Axis::Y(x) => [[x, 0.0], [x, 10.0]],
    };
    all.push(json!({"type": "line", "from": to[0].map(round), "to": to[1].map(round), "construction": true}));
    let sketch = format!("{name} section");
    [
        json!({"tool": "create_sketch", "args": {"plane": "front", "name": sketch, "entities": all}}),
        json!({"tool": "revolve", "args": {"sketch": sketch, "angle_deg": 360, "cut": cut, "name": name}}),
    ]
}

/// A sketch on a standard plane, extruded along its normal from `from` on.
fn block(name: &str, plane: &str, entities: Vec<Value>, from: f64, depth: f64) -> [Value; 2] {
    let sketch = format!("{name} sketch");
    [
        json!({"tool": "create_sketch", "args": {"plane": plane, "name": sketch, "entities": entities}}),
        json!({"tool": "extrude", "args": {"sketch": sketch, "depth": round(depth), "start_offset": round(from), "name": name}}),
    ]
}

/// The front outline, this wide to both sides.
fn slab(name: &str, o: &Outline, wide: f64) -> [Value; 2] {
    let mut s = block(name, "front", drawn(o, |p| p), 0.0, wide);
    s[1]["args"]["end"] = "mid_plane".into();
    s
}

/// As a body of its own, as what is only fastened on is: it is drawn apart
/// and keeps its color, and nothing has to be joined.
fn own(mut s: [Value; 2]) -> [Value; 2] {
    s[1]["args"]["merge"] = false.into();
    s
}

fn paint(feature: &str, rgb: V) -> Value {
    json!({"tool": "set_appearance", "args": {"color": rgb, "feature": feature}})
}

/// A dished end: its outline from the rim (0, r) to the axis, `grow` more
/// or less than the shape. How deep it is comes with it.
fn dish(r: f64, wall: f64, grow: f64) -> (Vec<Seg>, f64) {
    let d = 2.0 * r;
    let (crown, knuckle) = (0.8 * d, (0.154 * d).max(wall + 0.8));
    let away = ((crown - knuckle).powi(2) - (r - knuckle).powi(2)).sqrt();
    // The knuckle's center stands on the rim's line.
    let c = [-away, 0.0];
    let k = [0.0, r - knuckle];
    let l = crown - knuckle;
    let meet = [c[0] + (k[0] - c[0]) / l * (crown + grow), (k[1] - c[1]) / l * (crown + grow)];
    let deep = crown - away;
    (vec![Seg::Arc(k, meet), Seg::Arc(c, [deep + grow, 0.0])], deep)
}

/// The same segments, moved along the axis, or turned to face back.
fn moved(segs: &[Seg], by: f64, back: bool) -> Vec<Seg> {
    let f = |p: [f64; 2]| [by + if back { -p[0] } else { p[0] }, p[1]];
    segs.iter().map(|s| match s { Seg::Line(p) => Seg::Line(f(*p)), Seg::Arc(c, p) => Seg::Arc(f(*c), f(*p)) }).collect()
}

/// The other way round, from their end to `start`.
fn reversed(start: [f64; 2], segs: &[Seg]) -> Vec<Seg> {
    let mut ends = vec![start];
    ends.extend(segs.iter().map(|s| match s { Seg::Line(p) | Seg::Arc(_, p) => *p }));
    segs.iter().enumerate().rev().map(|(k, s)| match s { Seg::Line(_) => Seg::Line(ends[k]), Seg::Arc(c, _) => Seg::Arc(*c, ends[k]) }).collect()
}

/// Hexagons round a center.
fn hexes(center: [f64; 2], r: f64, count: u32, across: f64) -> Vec<Value> {
    ring(center, r, count).map(|c| json!({"type": "polygon", "center": c.map(round), "diameter": round(across / 0.866), "sides": 6})).collect()
}

fn ring(center: [f64; 2], r: f64, count: u32) -> impl Iterator<Item = [f64; 2]> {
    (0..count).map(move |k| {
        let a = std::f64::consts::PI * (2 * k + 1) as f64 / count as f64;
        [center[0] + r * a.cos(), center[1] + r * a.sin()]
    })
}

fn bolt_circle(f: &Flange, center: [f64; 2]) -> Vec<Value> {
    ring(center, f.circle / 2.0, f.holes).map(|c| circle(c, f.hole)).collect()
}

/// The bolt holes of a flange square to `plane`'s normal, its near side at `from`.
fn holes(name: &str, plane: &str, center: [f64; 2], from: f64, f: &Flange) -> [Value; 2] {
    let mut s = block(name, plane, bolt_circle(f, center), from, f.t);
    (s[1]["args"]["cut"], s[1]["args"]["reverse"]) = (true.into(), true.into());
    s
}

/// The bolts of a flange: their size and how it is written.
fn bolt(p: &Pipe) -> (f64, &'static str) {
    let hole = p.flange().hole;
    match p.standard {
        Standard::Asme(_) if hole < 17.0 => (12.7, "1/2 in"),
        Standard::Asme(_) if hole < 20.0 => (15.875, "5/8 in"),
        Standard::Asme(_) => (19.05, "3/4 in"),
        _ if hole < 16.0 => (12.0, "M12"),
        _ if hole < 20.0 => (16.0, "M16"),
        _ => (20.0, "M20"),
    }
}

/// How far a hub behind a flange may reach without touching the nuts.
fn clear(f: &Flange) -> f64 {
    f.circle / 2.0 - f.hole * 0.8
}

/// How much room a nut with its washer and thread takes behind a flange.
fn nut_room(p: &Pipe) -> f64 {
    bolt(p).0 * 1.4
}

fn hub(p: &Pipe) -> f64 {
    (p.od() * 0.6).min(clear(p.flange()) - 3.0).max(p.od() / 2.0 + 0.5)
}

/// The round between a flange and its hub.
fn root(p: &Pipe) -> f64 {
    (clear(p.flange()) - hub(p)).clamp(1.0, 6.0)
}

/// What holds two flanges together: the gasket between them, if any, and
/// the bolts as one component, or as one for each article.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    /// How thick the gasket is: the faces are that far apart. 0: none.
    pub gasket: f64,
    pub bolts: bool,
    pub apart: bool,
    /// How thick the bolts are, as M16, and how long they are, where the
    /// user has chosen that.
    pub size: Option<f64>,
    pub long: Option<Long>,
    pub grade: Option<Grade>,
}

/// A length that was chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Long {
    Mm(f64),
    /// In quarters of an inch.
    Quarters(f64),
}

impl Long {
    /// As "65 mm" or "2 3/4 in".
    pub fn read(s: &str) -> Option<Long> {
        if let Some(mm) = s.strip_suffix(" mm") {
            return mm.parse().ok().map(Long::Mm);
        }
        let mut n = 0.0;
        for w in s.strip_suffix(" in")?.split(' ') {
            n += match w.split_once('/') {
                Some((a, b)) => a.parse::<f64>().ok()? / b.parse::<f64>().ok()?,
                None => w.parse().ok()?,
            };
        }
        Some(Long::Quarters(n * 4.0))
    }

    fn mm(self) -> f64 {
        match self {
            Long::Mm(l) => l,
            Long::Quarters(n) => n * 6.35,
        }
    }
}

/// What the bolts are made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grade {
    Zinc,
    A2,
    A4,
}

impl Grade {
    pub fn read(s: &str) -> Option<Grade> {
        match s {
            _ if s.contains("8.8") => Some(Grade::Zinc),
            _ if s.contains("A2") => Some(Grade::A2),
            _ if s.contains("A4") => Some(Grade::A4),
            _ => None,
        }
    }

    /// As it is ordered: bolts, the nuts that go with them, and washers.
    fn names(self) -> [&'static str; 3] {
        match self {
            Grade::Zinc => ["8.8 zinc plated", "8 zinc plated", "zinc plated"],
            Grade::A2 => ["A2-70", "A2-70", "A2"],
            Grade::A4 => ["A4-70", "A4-70", "A4"],
        }
    }

    fn color(self) -> V {
        if self == Grade::Zinc { [0.62, 0.66, 0.7] } else { [0.8, 0.81, 0.82] }
    }
}

/// The name of an article and how many it is, of a name that has that in
/// it: as "Nuts M16, 4 pcs, A2-70".
pub fn pieces(name: &str) -> Option<(String, usize)> {
    let (first, rest) = name.split_once(" pcs")?;
    let (what, n) = first.rsplit_once(", ")?;
    Some((format!("{what}{rest}"), n.parse().ok()?))
}

/// Is this a part of a joint, that lies within the flanges?
pub fn in_joint(tag: &str) -> bool {
    ["bolts", "nuts", "washers", "gasket"].iter().any(|t| tag.ends_with(t))
}

/// The lengths hexagon bolts are made in, mm: ISO 4014 and ISO 4017. Longer
/// ones go in steps of 20.
const LENGTHS: [f64; 19] = [25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 55.0, 60.0, 65.0, 70.0, 80.0, 90.0, 100.0, 110.0, 120.0, 130.0, 140.0, 150.0, 160.0];

/// The next length there is, mm, and how it is written: in inches by quarters
/// up to 6, by halves above.
fn bought(needed: f64, inches: bool) -> (f64, String) {
    if inches {
        let step = if needed > 152.4 { 2.0 } else { 4.0 };
        let n = (needed / 25.4 * step - 1e-6).ceil() * 4.0 / step;
        let (whole, rest) = ((n / 4.0).floor(), ["", "1/4", "1/2", "3/4"][(n as usize) % 4]);
        return (n * 6.35, if rest.is_empty() { format!("{whole} in") } else { format!("{whole} {rest} in") });
    }
    let l = LENGTHS.into_iter().find(|l| *l >= needed - 1e-6).unwrap_or((needed / 20.0 - 1e-6).ceil() * 20.0);
    (l, l.to_string())
}

/// The gasket between two flanges, from the origin along +X: as wide as the
/// bolts leave room for (EN 1514-1, ASME B16.21).
pub fn gasket(p: &Pipe, thick: f64) -> Part {
    let (f, (d, _)) = (p.flange(), bolt(p));
    let steel = crate::sizes::SIZES.iter().find(|s| s.pn16.circle == f.circle && s.pn16.od == f.od).filter(|_| p.glue().is_some());
    let (inner, outer) = match p.standard {
        Standard::Asme(_) => (p.od(), f.circle - d),
        _ => (steel.map_or(p.od(), |s| s.iso.0).ceil(), f.circle - d - 2.0),
    };
    let steps = block("Gasket", "right", vec![circle([0.0; 2], outer), circle([0.0; 2], inner)], 0.0, thick).into_iter().chain([color(if p.glue().is_some() { RUBBER } else { FIBRE })]).collect();
    Part { name: format!("Gasket {}, {} mm", flange_name(p), round(thick)), steps, ports: vec![], along: Along::X, length: thick, code: None }
}

/// How wide the washers of these bolts are, ISO 7089.
const CHOSEN: [(f64, f64); 5] = [(10.0, 20.0), (12.0, 24.0), (16.0, 30.0), (20.0, 37.0), (24.0, 44.0)];

/// The flange a pipe has, as it is called.
fn flange_name(p: &Pipe) -> String {
    format!("{} {}", p.glue().and_then(|g| g.flange).unwrap_or(p.label()), if p.glue().is_some() { "PN16" } else { p.rating() })
}

/// The bolts of a joint: those that go with the flange, or those chosen.
fn chosen(p: &Pipe, j: &Joint) -> Result<(f64, String), String> {
    let (own, name) = bolt(p);
    let Some(d) = j.size else { return Ok((own, name.into())) };
    let (hole, flange) = (p.flange().hole, flange_name(p));
    let largest = CHOSEN.iter().rfind(|c| c.0 + 1.0 <= hole).map_or(d, |c| c.0);
    if d > largest {
        return Err(format!("M{d} bolts do not go through the holes of a {flange} flange, which are {hole} mm. M{largest} is the largest that does."));
    }
    if CHOSEN.iter().any(|c| c.0 == d && c.1 <= hole) {
        return Err(format!("M{d} bolts are too thin for a {flange} flange: their washers fall into its holes, which are {hole} mm. M{largest} goes with them."));
    }
    Ok((d, format!("M{d}")))
}

/// The bolts, washers and nuts of two flanges, and what each is called in
/// its tag. The face of the one under the heads is at the origin, the other
/// is as far along +X as the gasket is thick; each is as `thick` as said, or
/// as a common one.
pub fn bolts(p: &Pipe, thick: [Option<f64>; 2], j: &Joint) -> Result<Vec<(&'static str, Part)>, String> {
    let (f, gap, (d, size)) = (p.flange(), j.gasket, chosen(p, j)?);
    // ISO 4014, 4032 and 7089, near enough for the others.
    let washer = match d {
        d if d < 11.0 => 2.0,
        d if d < 12.5 => 2.5,
        d if d < 22.0 => 3.0,
        _ => 4.0,
    };
    let (head, nut) = (d * 0.625, d * 0.9);
    let [near, far] = thick.map(|t| t.unwrap_or(f.t));
    // Two turns of the thread stand out of the nut.
    let needed = near + gap + far + 2.0 * washer + nut + d * 0.27;
    let inches = matches!(p.standard, Standard::Asme(_)) && j.size.is_none();
    let (least, short) = bought(needed, inches);
    let (long, told) = match j.long {
        None => (least, short),
        Some(l) => {
            let unit = if inches { "" } else { " mm" };
            if inches != matches!(l, Long::Quarters(_)) {
                let other = if inches { "in inches. Choose a length in inches, or a size in millimetres, as M16, as well" } else { "in millimetres. Choose a length in millimetres" };
                return Err(format!("{size} bolts are made {other}. Here they have to be at least {short}{unit} long."));
            }
            let (long, told) = bought(l.mm(), inches);
            if long < needed - 1e-6 {
                let gasket = if gap > 0.0 { format!(", a gasket of {} mm", round(gap)) } else { String::new() };
                return Err(format!("{size} bolts of {told}{unit} are too short: flanges of {} and {} mm{gasket}, washers and nut need at least {short}{unit}.", round(near), round(far)));
            }
            (long, told)
        }
    };
    let far = gap + far;
    let at = || ring([0.0; 2], f.circle / 2.0, f.holes);
    let hexes = || hexes([0.0; 2], f.circle / 2.0, f.holes, d * 1.5);
    let rings = || -> Vec<Value> { at().map(|c| circle(c, d * 1.85)).collect() };
    let under = -near - washer;
    let shanks: Vec<Value> = block("Bolts", "right", at().map(|c| circle(c, d)).collect(), under - head * 0.5, long + head * 0.5).into();
    let heads = block("Heads", "right", hexes(), under - head, head);
    let washers: Vec<Value> = block("Washers", "right", rings(), far, washer).into_iter().chain(block("Washers behind", "right", rings(), under, washer)).collect();
    let nuts = block("Nuts", "right", hexes(), far + washer, nut);
    let of = |k: usize| j.grade.map_or(String::new(), |g| format!(", {}", g.names()[k]));
    let (dark, light) = j.grade.map_or((DARK, STEM), |g| (g.color(), g.color()));
    let part = |name: String, steps: Vec<Value>| Part { name, steps, ports: vec![], along: Along::X, length: 0.0, code: None };
    let n = f.holes;
    if !j.apart {
        let steps = shanks.into_iter().chain(washers).chain(heads).chain(nuts).chain([color(dark), paint("Bolts", light)]).collect();
        return Ok(vec![("bolts", part(format!("Bolt set {size} x {told}, {n} pcs{}", of(0)), steps))]);
    }
    // (Each ring is a hole to what goes through it.)
    let holed = |s: Vec<Value>, name: &str, from: f64, to: f64| {
        let mut h = block(name, "right", at().map(|c| circle(c, d)).collect(), from, to - from);
        // (A cut goes the other way than a boss, unless it is reversed.)
        (h[1]["args"]["cut"], h[1]["args"]["reverse"]) = (true.into(), true.into());
        s.into_iter().chain(h).chain([color(light)]).collect::<Vec<_>>()
    };
    Ok(vec![
        ("bolts", part(format!("Bolts {size} x {told}, {n} pcs{}", of(0)), shanks.into_iter().chain(heads).chain([color(dark)]).collect())),
        ("nuts", part(format!("Nuts {size}, {n} pcs{}", of(1)), holed(nuts.into(), "Threads", far + washer, far + washer + nut))),
        ("washers", part(format!("Washers {size}, {} pcs{}", 2 * n, of(2)), holed(washers, "Holes", under, far + washer))),
    ])
}

/// How far the bolts of a joint stand out behind flanges that are this thick.
pub fn stands_out(p: &Pipe, thick: f64, j: &Joint) -> f64 {
    let own = thick + bolt(p).0 * 1.5 + 13.0;
    // (Those that were chosen may be longer than they have to be.)
    j.long.map_or(own, |l| own.max(l.mm() - thick - j.gasket))
}

fn raised(f: &Flange) -> f64 {
    f.circle - f.hole - 6.0
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    WeldNeck,
    SlipOn,
    Blind,
}

/// How far from the face of a slip-on flange its pipe ends.
pub fn set_back(p: &Pipe) -> f64 {
    p.wall() + 1.0
}

/// A flange, its face at the origin, the pipe side along +X.
pub fn flange(p: &Pipe, kind: Kind) -> Part {
    let f = p.flange();
    let (ro, rr, rp) = (f.od / 2.0, raised(f) / 2.0, p.od() / 2.0);
    let face = Port { name: "face", at: [0.0; 3], out: [-1.0, 0.0, 0.0], size: p.label(), kind: "flange", thick: 0.0 };
    let (hub, root) = (hub(p), root(p));
    let rim = |inner: f64| vec![[0.0, inner, 0.0], [0.0, rr, 0.0], [RAISED, rr, 0.0], [RAISED, ro, EDGE], [f.t, ro, EDGE]];
    let (what, outline, length) = match kind {
        Kind::WeldNeck => {
            let straight = (f.neck - f.t) * 0.25;
            let b = p.bore() / 2.0;
            let mut o = rim(b);
            o.extend([[f.t, hub, root], [f.neck - straight, rp, 8.0], [f.neck, rp, 0.0], [f.neck, b, 0.0]]);
            ("Weld neck flange", o, f.neck)
        }
        Kind::SlipOn => {
            let end = f.t + (f.neck - f.t) * 0.3;
            let mut o = rim(rp);
            o.extend([[f.t, hub, root], [end, hub - 0.4, EDGE], [end, rp, 0.0]]);
            ("Slip-on flange", o, set_back(p))
        }
        Kind::Blind => {
            let mut o = rim(0.0);
            o.push([f.t, 0.0, 0.0]);
            ("Blind flange", o, f.t)
        }
    };
    let mut steps = turn("Body", Axis::X(0.0), &rounded(&outline), false).to_vec();
    steps.extend(holes("Bolt holes", "right", [0.0; 2], 0.0, f));
    let mut ports = vec![face];
    if kind != Kind::Blind {
        ports.push(Port { name: "pipe", at: [length, 0.0, 0.0], out: [1.0, 0.0, 0.0], size: p.label(), kind: "pipe", thick: 0.0 });
    }
    let size = if kind == Kind::WeldNeck { p.full() } else { p.label().to_string() };
    Part { name: format!("{what} {size} {}", p.rating()), steps, ports, along: Along::X, length, code: None }
}

/// A concentric reducer, its large end at the origin, along +X.
pub fn reducer(large: &Pipe, small: &Pipe) -> Part {
    let h = large.size.reducer;
    let (a, b, r) = (h * 0.2, h * 0.8, h * 0.6);
    let (ro, ri, so, si) = (large.od() / 2.0, large.bore() / 2.0, small.od() / 2.0, small.bore() / 2.0);
    let o = rounded(&[[0.0, ri, 0.0], [0.0, ro, 0.0], [a, ro, r], [b, so, r], [h, so, 0.0], [h, si, 0.0], [b, si, r], [a, ri, r]]);
    Part {
        name: format!("Reducer {} to {}", large.full(), small.full()),
        steps: turn("Body", Axis::X(0.0), &o, false).to_vec(),
        ports: vec![
            Port { name: "large", at: [0.0; 3], out: [-1.0, 0.0, 0.0], size: large.label(), kind: "pipe", thick: 0.0 },
            Port { name: "small", at: [h, 0.0, 0.0], out: [1.0, 0.0, 0.0], size: small.label(), kind: "pipe", thick: 0.0 },
        ],
        along: Along::X,
        length: h,
        code: None,
    }
}

/// A cap, its weld end at the origin, along +X.
pub fn cap(p: &Pipe) -> Part {
    let (h, ro, w) = (p.size.cap, p.od() / 2.0, p.wall());
    let (outside, deep) = dish(ro, w, 0.0);
    let (inside, _) = dish(ro, w, -w);
    let rim = h - deep;
    let mut segs = vec![Seg::Line([rim, ro])];
    segs.extend(moved(&outside, rim, false));
    segs.push(Seg::Line([h - w, 0.0]));
    segs.extend(reversed([rim, ro - w], &moved(&inside, rim, false)));
    segs.extend([Seg::Line([0.0, ro - w]), Seg::Line([0.0, ro])]);
    Part {
        name: format!("Cap {}", p.full()),
        steps: turn("Body", Axis::X(0.0), &Outline { start: [0.0, ro], segs }, false).to_vec(),
        ports: vec![Port { name: "pipe", at: [0.0; 3], out: [-1.0, 0.0, 0.0], size: p.label(), kind: "pipe", thick: 0.0 }],
        along: Along::X,
        length: h,
        code: None,
    }
}

/// An equal tee from the origin along +Z, its branch along +X.
pub fn tee(p: &Pipe) -> Part {
    let c = p.size.tee;
    let out = |name, at, out| Port { name, at, out, size: p.label(), kind: "pipe", thick: 0.0 };
    Part {
        name: format!("Tee {}", p.full()),
        steps: vec![
            cylinder([0.0; 3], "z", p.od(), 2.0 * c, false),
            cylinder([0.0, 0.0, c], "x", p.od(), c, false),
            cylinder([0.0; 3], "z", p.bore(), 2.0 * c, true),
            cylinder([0.0, 0.0, c], "x", p.bore(), c, true),
        ],
        ports: vec![out("in", [0.0; 3], [0.0, 0.0, -1.0]), out("out", [0.0, 0.0, 2.0 * c], [0.0, 0.0, 1.0]), out("branch", [c, 0.0, c], [1.0, 0.0, 0.0])],
        along: Along::Z,
        length: 2.0 * c,
        code: None,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Valve {
    Gate,
    Ball,
    Check,
}

/// The outline of a flange at the far end of a neck of this radius, whose
/// face is at `end`: from the neck to the axis.
fn nozzle(p: &Pipe, neck: f64, end: f64) -> Vec<[f64; 3]> {
    let f = p.flange();
    let (ro, rr) = (f.od / 2.0, raised(f) / 2.0);
    vec![[end - f.t, neck, root(p)], [end - f.t, ro, EDGE], [end - RAISED, ro, EDGE], [end - RAISED, rr, 0.0], [end, rr, 0.0], [end, 0.0, 0.0]]
}

/// A flanged valve from the origin along +X, its handle toward +Y.
pub fn valve(p: &Pipe, kind: Valve) -> Part {
    let (f, l, od) = (p.flange(), p.valve(), p.od());
    let (mid, ro) = (l / 2.0, f.od / 2.0);
    let (hub, room) = (hub(p), nut_room(p));
    let body = (od * 0.6 + 8.0).min(clear(f) - 2.0).max(hub + 1.0);
    // Between the nuts of the two flanges.
    let neck = (od * 0.55 + 6.0).min(mid - f.t - room - 2.0).min(body * 0.92);
    let wide = neck * 0.8;
    let mut s = vec![];
    let mut o: Vec<[f64; 3]> = nozzle(p, hub, l).into_iter().rev().map(|[x, r, e]| [l - x, r, e]).collect();
    let shoulder = (f.t + room).min(mid - wide - 2.0);
    o.extend([[shoulder, hub, 8.0], [mid - wide, body, 12.0]]);
    if kind == Valve::Ball {
        // Its two halves meet in a collar.
        let (c, w) = (body + od * 0.05 + 2.0, wide * 0.35);
        o.extend([[mid - w, body, 2.0], [mid - w, c, EDGE], [mid - 0.6, c, 0.0], [mid - 0.6, c - 1.5, 0.0], [mid + 0.6, c - 1.5, 0.0], [mid + 0.6, c, 0.0], [mid + w, c, EDGE], [mid + w, body, 2.0]]);
    }
    o.extend([[mid + wide, body, 12.0], [l - shoulder, hub, 8.0]]);
    o.extend(nozzle(p, hub, l));
    s.extend(turn("Body", Axis::X(0.0), &rounded(&o), false));
    s.extend(holes("Inlet holes", "right", [0.0; 2], 0.0, f));
    s.extend(holes("Outlet holes", "right", [0.0; 2], l - f.t, f));

    let axis = Axis::Y(mid);
    let stem = od * 0.07 + 3.5;
    let mut looks = vec![];
    let name = match kind {
        Valve::Ball => {
            let (top, pad) = (ro + 4.0, stem * 2.6);
            s.extend(turn("Bonnet", axis, &rounded(&[[0.0, 0.0, 0.0], [0.0, neck * 0.75, 0.0], [body * 1.02, neck * 0.75, 4.0], [body * 1.25, pad * 0.75, 4.0], [top - stem, pad * 0.75, 3.0], [top - stem, pad, EDGE], [top, pad, EDGE], [top, 0.0, 0.0]]), false));
            s.push(cylinder([0.0; 3], "x", p.bore(), l, true));
            // The lever rises from the stem and goes on level.
            let (t, w) = (stem * 0.6, stem * 2.2);
            let (from, out) = (top + stem, l * 0.5 + od * 1.8);
            let (up, grip) = (from + stem * 2.5, (stem * 1.25).max(6.5));
            let bend = mid + pad + stem * 3.0;
            let begin = (mid + out * 0.5).max(bend + 2.0);
            s.extend(own(turn("Stem", axis, &rounded(&[[top, 0.0, 0.0], [top, stem, 0.0], [from, stem, 0.0], [from, 0.0, 0.0]]), false)));
            s.extend(own(slab("Lever", &rounded(&[[mid - w * 0.75, from, 0.0], [mid + pad, from, 6.0], [bend, up, 6.0 + t], [begin, up, 0.0], [begin, up + t, 0.0], [bend - t * 0.4, up + t, 6.0], [mid + pad - t * 0.4, from + t, 6.0 + t], [mid - w * 0.75, from + t, 0.0]]), w)));
            s.extend(own(block("Stem nut", "top", hexes([mid, 0.0], 0.0, 1, stem * 2.9), from + t, stem * 0.9)));
            let axis = Axis::X(up + t / 2.0);
            s.extend(own(turn("Grip", axis, &rounded(&[[begin, 0.0, 0.0], [begin, grip, grip * 0.4], [mid + out, grip, grip * 0.8], [mid + out, 0.0, 0.0]]), false)));
            looks.extend([("Stem", STEM), ("Lever", STEM), ("Stem nut", DARK), ("Grip", RED)]);
            "Ball valve"
        }
        _ => {
            // The bonnet is bolted on, above the flanges of the pipe.
            let b = (od * 0.06 + 5.0).min(14.0);
            let half = b * 0.9;
            let edge = (neck + 2.7 * b).min(mid - 0.5);
            let circle_r = (edge + neck) / 2.0 + b * 0.1;
            let low = ro + b * 0.9 + 1.0;
            let high = low + 2.0 * half + 1.0;
            let seam = low + half;
            let mut o = vec![[0.0, 0.0, 0.0], [0.0, neck, 0.0], [low, neck, 1.5], [low, edge, EDGE], [seam, edge, 0.0], [seam, edge - 1.2, 0.0], [seam + 1.0, edge - 1.2, 0.0], [seam + 1.0, edge, 0.0], [high, edge, EDGE]];
            let inner = neck - b * 0.35;
            let gland = stem * 2.0;
            let count = if od < 45.0 { 4 } else if od < 120.0 { 6 } else { 8 };
            let mut top = high;
            if kind == Valve::Gate {
                top = high + od * 0.55 + 14.0;
                o.extend([[high, inner, 2.0], [high + (top - high) * 0.45, inner * 0.9, 10.0], [high + (top - high) * 0.7, gland, 6.0], [top - stem, gland, 1.0], [top - stem, gland * 1.35, 1.0], [top, gland * 1.35, 1.0], [top, 0.0, 0.0]]);
            } else {
                top += od * 0.16 + 6.0;
                o.extend([[high, inner, 2.0], [top, inner * 0.85, 10.0], [top, 0.0, 0.0]]);
            }
            s.extend(turn("Bonnet", axis, &rounded(&o), false));
            s.push(cylinder([0.0; 3], "x", p.bore(), l, true));
            let nuts = hexes([mid, 0.0], circle_r, count, b * 1.5);
            s.extend(own(block("Bonnet nuts", "top", nuts.clone(), high, b * 0.8)));
            s.extend(own(block("Bonnet bolts", "top", nuts, low - b * 0.65, b * 0.65)));
            s.extend(own(block("Bonnet threads", "top", ring([mid, 0.0], circle_r, count).map(|c| circle(c, b)).collect(), high + b * 0.8, b * 0.3)));
            looks.extend([("Bonnet nuts", DARK), ("Bonnet bolts", DARK), ("Bonnet threads", STEM)]);
            if kind == Valve::Gate {
                let wheel = od * 0.9 + 24.0;
                let rim = od * 0.045 + 3.0;
                let at = top + rim * 2.0 + stem * 2.5;
                let boss = stem * 1.9;
                let (from, to) = (at - rim * 1.4, at + rim * 1.4);
                let end = to + stem * 1.5;
                s.extend(own(turn("Stem", axis, &rounded(&[[top, 0.0, 0.0], [top, stem, 0.0], [end, stem, 1.0], [end, 0.0, 0.0]]), false)));
                let mut ring = Outline { start: [at, wheel - rim], segs: vec![] };
                for q in [[at + rim, wheel], [at, wheel + rim], [at - rim, wheel], [at, wheel - rim]] {
                    ring.segs.push(Seg::Arc([at, wheel], q));
                }
                s.extend(own(turn("Rim", axis, &ring, false)));
                s.extend(own(turn("Wheel hub", axis, &rounded(&[[from, stem, 0.0], [from, boss, 2.0], [to, boss, 2.0], [to, stem, 0.0]]), false)));
                // Flat spokes from the hub into the rim.
                let half = rim * 0.75;
                let spokes = (0..5).map(|k| {
                    let (sin, cos) = (std::f64::consts::TAU * (k as f64 + 0.5) / 5.0).sin_cos();
                    let p = [[boss * 0.85, -half], [wheel, -half], [wheel, half], [boss * 0.85, half]].map(|[a, b]| [round(mid + a * cos - b * sin), round(a * sin + b * cos)]);
                    json!({"type": "polyline", "points": p, "closed": true})
                });
                s.extend(own(block("Spokes", "top", spokes.collect(), at - rim * 0.5, rim)));
                let mut nut = hexes([mid, 0.0], 0.0, 1, stem * 2.9);
                nut.push(circle([mid, 0.0], 2.0 * stem));
                s.extend(own(block("Stem nut", "top", nut, to, stem * 1.1)));
                looks.push(("Spokes", RED));
                looks.extend([("Stem", STEM), ("Wheel hub", RED), ("Rim", RED), ("Stem nut", DARK)]);
                "Gate valve"
            } else {
                // Which way it lets through.
                let a = inner * 0.5;
                let arrow = [[-a, -0.2 * a], [0.1 * a, -0.2 * a], [0.1 * a, -0.6 * a], [a, 0.0], [0.1 * a, 0.6 * a], [0.1 * a, 0.2 * a], [-a, 0.2 * a]].map(|[x, y]| [round(mid + x), round(y)]);
                s.extend(own(block("Flow arrow", "top", vec![json!({"type": "polyline", "points": arrow, "closed": true})], top, 1.5)));
                looks.push(("Flow arrow", [0.95, 0.95, 0.93]));
                "Check valve"
            }
        }
    };
    s.push(color([0.13, 0.3, 0.55]));
    s.extend(looks.into_iter().map(|(f, c)| paint(f, c)));
    let end = |name, x: f64, out| Port { name, at: [x, 0.0, 0.0], out: [out, 0.0, 0.0], size: p.label(), kind: "flange", thick: 0.0 };
    Part { name: format!("{name} {} {}", p.label(), p.rating()), steps: s, ports: vec![end("in", 0.0, -1.0), end("out", l, 1.0)], along: Along::Up, length: l, code: None }
}

/// An end suction pump, its shaft along X through the origin, up is +Y.
/// `length` is how high the shaft is.
pub fn pump(p: &Pipe) -> Part {
    let (f, od) = (p.flange(), p.od());
    let d = (2.6 * od + 60.0).max(f.od * 1.15);
    let w = 1.1 * od + 30.0;
    let (sx, dy) = (w / 2.0 + f.t + (0.8 * od).max(32.0), d / 2.0 + f.t + (0.6 * od).max(32.0));
    let h = (d / 2.0 + 40.0).ceil();
    let (r, neck) = (d / 2.0, hub(p));
    let cover = d * 0.06;
    // From the casing back: the cover, the guard round the coupling, the motor.
    let plate = -w / 2.0 - cover;
    let gap = d * 0.35;
    let front = plate - gap;
    let long = d * 1.15;
    let back = front - long;
    let motor = d * 0.34;
    let mut s = vec![];
    let mut o = vec![[plate, 0.0, 0.0], [plate, r * 0.98, EDGE], [-w / 2.0, r * 0.98, EDGE], [-w / 2.0, r * 0.9, 2.0], [-w / 2.0 + w * 0.12, r, w * 0.2], [w * 0.38, r, w * 0.35], [w / 2.0, neck * 1.35, w * 0.2], [w / 2.0 + (sx - f.t - w / 2.0) * 0.4, neck, 10.0]];
    o.extend(nozzle(p, neck, sx));
    s.extend(turn("Casing", Axis::X(0.0), &rounded(&o), false));
    let mut o = vec![[0.0, 0.0, 0.0], [0.0, neck, 0.0]];
    o.extend(nozzle(p, neck, dy));
    s.extend(turn("Discharge", Axis::Y(0.0), &rounded(&o), false));
    s.extend(holes("Suction holes", "right", [0.0; 2], sx - f.t, f));
    s.extend(holes("Discharge holes", "top", [0.0; 2], dy - f.t, f));
    let b = (d * 0.04).clamp(6.0, 16.0);
    // Feet on a base plate.
    let foot = |x: f64, wide: f64, top: f64| rounded(&[[x - wide / 2.0 - 8.0, -h + 15.0, 0.0], [x + wide / 2.0 + 8.0, -h + 15.0, 0.0], [x + wide / 2.0, -h + 28.0, 8.0], [x + wide / 2.0, top, 0.0], [x - wide / 2.0, top, 0.0], [x - wide / 2.0, -h + 28.0, 8.0]]);
    s.extend(slab("Casing foot", &foot(0.0, w * 0.5, -r * 0.5), d * 0.42));
    s.push(cylinder([0.0; 3], "x", p.bore(), sx, true));
    s.push(cylinder([0.0; 3], "y", p.bore(), dy, true));
    s.extend(own(block("Cover bolts", "right", hexes([0.0; 2], r * 0.98 - b * 1.1, 8, b * 1.5), plate - b * 0.7, b * 0.7)));
    s.extend(own(turn("Coupling guard", Axis::X(0.0), &rounded(&[[front, 0.0, 0.0], [front, d * 0.17, 0.0], [plate, d * 0.17, 0.0], [plate, 0.0, 0.0]]), false)));
    // The motor: a finned frame between two end shields, and the cowl of its fan.
    let (bell, cowl) = (long * 0.1, long * 0.24);
    let edge = motor * 1.12;
    s.extend(own(turn("End shield", Axis::X(0.0), &rounded(&[[front - bell, 0.0, 0.0], [front - bell, edge, EDGE], [front - bell * 0.4, edge, 5.0], [front, motor * 0.7, 3.0], [front, 0.0, 0.0]]), false)));
    s.extend(own(turn("Fan cowl", Axis::X(0.0), &rounded(&[[back, 0.0, 0.0], [back, edge, motor * 0.3], [back + cowl, edge, EDGE], [back + cowl, 0.0, 0.0]]), false)));
    let fins = 20;
    let mut points = vec![];
    for k in 0..fins {
        for (part, rad) in [(-0.24, motor * 0.97), (-0.17, motor * 1.1), (0.17, motor * 1.1), (0.24, motor * 0.97)] {
            let a = std::f64::consts::TAU * (k as f64 + part) / fins as f64;
            points.push([round(rad * a.cos()), round(rad * a.sin())]);
        }
    }
    s.extend(own(block("Motor", "right", vec![json!({"type": "polyline", "points": points, "closed": true})], back + cowl, long - bell - cowl)));
    let (bx, bw) = (front - bell - long * 0.34, long * 0.3);
    s.extend(own(slab("Terminal box", &rounded(&[[bx - bw / 2.0, motor * 0.8, 0.0], [bx + bw / 2.0, motor * 0.8, 0.0], [bx + bw / 2.0, motor * 1.5, 5.0], [bx - bw / 2.0, motor * 1.5, 5.0]]), motor * 0.8)));
    for (name, x) in [("Motor foot", front - bell - long * 0.08), ("Rear foot", back + cowl + long * 0.08)] {
        s.extend(own(slab(name, &foot(x, long * 0.1, -motor * 0.7), motor * 1.5)));
    }
    let (x0, x1, z) = (back + long * 0.05, w / 2.0 + 14.0, d * 0.42);
    let base = rounded(&[[x0, -z, 14.0], [x1, -z, 14.0], [x1, z, 14.0], [x0, z, 14.0]]);
    let mut all = drawn(&base, |q| q);
    for x in [x0 + 24.0, x1 - 24.0] {
        all.extend([circle([x, -z + 20.0], 14.0), circle([x, z - 20.0], 14.0)]);
    }
    s.extend(own(block("Base", "top", all, -h, 15.0)));
    s.push(color([0.1, 0.38, 0.42]));
    for n in ["Motor", "End shield", "Fan cowl", "Terminal box", "Motor foot", "Rear foot"] {
        s.push(paint(n, [0.2, 0.34, 0.55]));
    }
    s.extend([paint("Cover bolts", DARK), paint("Coupling guard", [0.95, 0.7, 0.1]), paint("Base", [0.24, 0.26, 0.29])]);
    let port = |name, at, out| Port { name, at, out, size: p.label(), kind: "flange", thick: 0.0 };
    Part {
        name: format!("Pump {} {}", p.label(), p.rating()),
        steps: s,
        ports: vec![port("suction", [sx, 0.0, 0.0], [1.0, 0.0, 0.0]), port("discharge", [0.0, dy, 0.0], [0.0, 1.0, 0.0])],
        along: Along::X,
        length: h,
        code: None,
    }
}

/// A tank on four legs on the origin, up is +Y, its nozzles along +X.
pub fn tank(p: &Pipe) -> Part {
    let (f, od) = (p.flange(), p.od());
    let d = (6.0 * od + 200.0).max(2.0 * f.od).round();
    let (r, wall) = (d / 2.0, 5.0);
    let (outside, deep) = dish(r, wall, 0.0);
    let (inside, _) = dish(r, wall, -wall);
    // Where its ends begin.
    let bottom = (deep + d * 0.16).round();
    let top = bottom + (1.5 * d).round();
    let (low, high) = ((bottom + f.od / 2.0 + 40.0).round(), (top - f.od / 2.0 - 40.0).round());
    let end = r + f.t + od.max(60.0);
    let shell = |r: f64, deep: f64, segs: &[Seg]| {
        let mut all = vec![Seg::Line([top, r])];
        all.extend(moved(segs, top, false));
        all.push(Seg::Line([bottom - deep, 0.0]));
        all.extend(reversed([bottom, r], &moved(segs, bottom, true)));
        Outline { start: [bottom, r], segs: all }
    };
    let axis = Axis::Y(0.0);
    let mut s = turn("Shell", axis, &shell(r, deep, &outside), false).to_vec();
    // A manhole with its cover.
    let (m, crown) = (d * 0.15, top + deep);
    let b = (d * 0.018).clamp(6.0, 16.0);
    let (seam, over) = (crown + d * 0.06, crown + d * 0.06 + 2.0 * b + 1.0);
    let rim = m + 3.0 * b;
    s.extend(turn("Manhole", axis, &rounded(&[[top, 0.0, 0.0], [top, m, 0.0], [seam, m, 3.0], [seam, rim, EDGE], [seam + b, rim, 0.0], [seam + b, rim - 1.5, 0.0], [seam + b + 1.0, rim - 1.5, 0.0], [seam + b + 1.0, rim, 0.0], [over, rim, EDGE], [over, 0.0, 0.0]]), false));
    s.extend(own(block("Manhole nuts", "top", hexes([0.0; 2], m + 1.5 * b, 12, b * 1.5), over, b * 0.8)));
    for (name, y) in [("Outlet", low), ("Inlet", high)] {
        // A pad round the nozzle, and the nozzle.
        let mut o = vec![[r * 0.5, 0.0, 0.0], [r * 0.5, hub(p), 0.0]];
        o.extend(nozzle(p, hub(p), end));
        s.extend(turn(name, Axis::X(y), &rounded(&o), false));
        s.extend(holes(&format!("{name} holes"), "right", [0.0, y], end - f.t, f));
    }
    // (Cut off inside with the rest.)
    let legs = |size: f64| [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]].iter().map(|q| circle([q[0] * d * 0.33, q[1] * d * 0.33], size)).collect::<Vec<_>>();
    s.extend(own(block("Legs", "top", legs(d * 0.085), 12.0, bottom + d * 0.12 - 12.0)));
    s.extend(own(block("Foot plates", "top", legs(d * 0.17), 0.0, 12.0)));
    s.extend(turn("Inside", axis, &shell(r - wall, deep - wall, &inside), true));
    for y in [low, high] {
        s.push(cylinder([0.0, y, 0.0], "x", p.bore(), end, true));
    }
    s.push(color([0.74, 0.77, 0.8]));
    s.extend([paint("Legs", [0.3, 0.33, 0.37]), paint("Foot plates", [0.3, 0.33, 0.37]), paint("Manhole nuts", DARK)]);
    let port = |name, y| Port { name, at: [end, y, 0.0], out: [1.0, 0.0, 0.0], size: p.label(), kind: "flange", thick: 0.0 };
    Part { name: format!("Tank {} {}", p.label(), p.rating()), steps: s, ports: vec![port("outlet", low), port("inlet", high)], along: Along::X, length: 0.0, code: None }
}

/// Up beside `u`, turned round it.
pub fn side(u: V, deg: f64) -> V {
    turned(beside(u), u, deg)
}
