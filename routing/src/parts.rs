//! The parts of a route, as modelling steps for Mendy, with their ports.

use crate::path::{V, beside, cross, turned};
use crate::sizes::{Flange, Pipe};
use serde_json::{Value, json};

/// Steel, kg per mm³.
const STEEL: f64 = 7.85e-6;
/// The raised face of a flange.
const RAISED: f64 = 2.0;

pub fn round(x: f64) -> f64 {
    (x * 1e4).round() / 1e4 + 0.0
}

/// Which of its own axes a part lies along.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Along {
    X,
    Z,
}

#[derive(Clone, Debug)]
pub struct Port {
    pub name: &'static str,
    pub at: V,
    pub out: V,
    pub size: &'static str,
    /// "pipe": a pipe is welded to it; "flange": a flange is bolted to it.
    pub kind: &'static str,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub steps: Vec<Value>,
    pub ports: Vec<Port>,
    pub along: Along,
    /// From where it begins to where the next one does.
    pub length: f64,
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
}

impl Placed {
    pub fn new(tag: impl Into<String>, part: Part, at: V, u: V, side: V) -> Placed {
        Placed { tag: tag.into(), part, at, u, side, cut: None }
    }

    /// From the part's own axes to the assembly's.
    pub fn turn(&self, v: V) -> V {
        let (x, z) = if self.part.along == Along::Z { (self.side, self.u) } else { (self.u, self.side) };
        let y = cross(z, x);
        [0, 1, 2].map(|i| v[0] * x[i] + v[1] * y[i] + v[2] * z[i])
    }

    /// Where a port of it is, and which way it faces.
    #[cfg(test)]
    pub fn port(&self, name: &str) -> (V, V) {
        let p = self.part.ports.iter().find(|p| p.name == name).unwrap();
        (crate::path::add(self.at, self.turn(p.at), 1.0), self.turn(p.out))
    }

    pub fn step(&self) -> Value {
        let (x, z) = if self.part.along == Along::Z { (self.side, self.u) } else { (self.u, self.side) };
        let list = |v: V| json!(v.map(|c| (c * 1e9).round() / 1e9 + 0.0));
        let ports: Vec<Value> = self.part.ports.iter().map(|p| json!({"name": p.name, "at": p.at.map(round), "direction": p.out, "size": p.size, "kind": p.kind, "depth": 0})).collect();
        json!({"tool": "make_component", "args": {"tag": self.tag, "name": self.part.name, "steps": self.part.steps, "ports": ports, "position": list(self.at), "z_axis": list(z), "x_axis": list(x)}})
    }
}

fn circle(center: [f64; 2], d: f64) -> Value {
    json!({"type": "circle", "center": center.map(round), "diameter": round(d)})
}

fn cylinder(base: V, axis: &str, d: f64, height: f64, cut: bool) -> Value {
    json!({"tool": "cylinder", "args": {"base": base.map(round), "axis": axis, "diameter": round(d), "height": round(height), "cut": cut}})
}

fn boxed(corner: V, size: V) -> Value {
    json!({"tool": "box", "args": {"corner": corner.map(round), "size": size.map(round)}})
}

fn color(rgb: V) -> Value {
    json!({"tool": "set_appearance", "args": {"color": rgb}})
}

pub fn pipe(p: &Pipe, length: f64) -> Part {
    Part {
        name: format!("Pipe {} L{}", p.full(), round((length * 100.0).round() / 100.0)),
        steps: vec![
            json!({"tool": "create_sketch", "args": {"plane": "front", "name": "Section", "entities": [circle([0.0; 2], p.od()), circle([0.0; 2], p.bore())]}}),
            json!({"tool": "extrude", "args": {"sketch": "Section", "depth": round(length), "name": "Pipe"}}),
        ],
        ports: vec![],
        along: Along::Z,
        length,
    }
}

pub fn mass(p: &Pipe, length: f64) -> f64 {
    std::f64::consts::PI * (p.od() - p.wall()) * p.wall() * length * STEEL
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
            Port { name: "in", at: [0.0; 3], out: [0.0, 0.0, -1.0], size: p.label(), kind: "pipe" },
            Port { name: "out", at: [r * (1.0 - c), 0.0, r * s], out: [s, 0.0, c], size: p.label(), kind: "pipe" },
        ],
        along: Along::Z,
        length: r * (angle.to_radians() / 2.0).tan(),
    }
}

/// Turned about X from a closed outline of (x, radius).
fn lathe(outline: &[[f64; 2]]) -> Vec<Value> {
    let far = outline.iter().map(|p| p[0]).fold(1.0, f64::max);
    let points: Vec<[f64; 2]> = outline.iter().map(|p| p.map(round)).collect();
    vec![
        json!({"tool": "create_sketch", "args": {"plane": "front", "name": "Section", "entities": [
            {"type": "polyline", "points": points, "closed": true}, {"type": "line", "from": [0, 0], "to": [round(far), 0], "construction": true}]}}),
        json!({"tool": "revolve", "args": {"sketch": "Section", "angle_deg": 360, "name": "Body"}}),
    ]
}

fn bolt_circle(f: &Flange) -> Vec<Value> {
    (0..f.holes)
        .map(|k| {
            let a = std::f64::consts::PI * (2 * k + 1) as f64 / f.holes as f64;
            circle([f.circle / 2.0 * a.cos(), f.circle / 2.0 * a.sin()], f.hole)
        })
        .collect()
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
    let face = Port { name: "face", at: [0.0; 3], out: [-1.0, 0.0, 0.0], size: p.label(), kind: "flange" };
    // The hub stays clear of the nuts.
    let hub = (rp * 1.22).min(rr - 1.0).max(rp + 0.5);
    let (what, outline, length) = match kind {
        Kind::WeldNeck => {
            let straight = (f.neck - f.t) * 0.25;
            let b = p.bore() / 2.0;
            ("Weld neck flange", vec![[0.0, b], [0.0, rr], [RAISED, rr], [RAISED, ro], [f.t, ro], [f.t, hub], [f.neck - straight, rp], [f.neck, rp], [f.neck, b]], f.neck)
        }
        Kind::SlipOn => {
            let end = f.t + (f.neck - f.t) * 0.3;
            ("Slip-on flange", vec![[0.0, rp], [0.0, rr], [RAISED, rr], [RAISED, ro], [f.t, ro], [f.t, hub + 3.0], [end, hub + 2.0], [end, rp]], set_back(p))
        }
        Kind::Blind => ("Blind flange", vec![[0.0, 0.0], [0.0, rr], [RAISED, rr], [RAISED, ro], [f.t, ro], [f.t, 0.0]], f.t),
    };
    let mut steps = lathe(&outline);
    steps.push(json!({"tool": "create_sketch", "args": {"plane": "right", "name": "Bolt holes", "entities": bolt_circle(f)}}));
    steps.push(json!({"tool": "extrude", "args": {"sketch": "Bolt holes", "cut": true, "end": "through_all", "reverse": true}}));
    let mut ports = vec![face];
    if kind != Kind::Blind {
        ports.push(Port { name: "pipe", at: [length, 0.0, 0.0], out: [1.0, 0.0, 0.0], size: p.label(), kind: "pipe" });
    }
    let size = if kind == Kind::WeldNeck { p.full() } else { p.label().to_string() };
    Part { name: format!("{what} {size} {}", p.rating()), steps, ports, along: Along::X, length }
}

/// A concentric reducer, its large end at the origin, along +X.
pub fn reducer(large: &Pipe, small: &Pipe) -> Part {
    let h = large.size.reducer;
    let (a, b) = (h * 0.2, h * 0.8);
    let (ro, ri, so, si) = (large.od() / 2.0, large.bore() / 2.0, small.od() / 2.0, small.bore() / 2.0);
    Part {
        name: format!("Reducer {} to {}", large.full(), small.full()),
        steps: lathe(&[[0.0, ri], [0.0, ro], [a, ro], [b, so], [h, so], [h, si], [b, si], [a, ri]]),
        ports: vec![
            Port { name: "large", at: [0.0; 3], out: [-1.0, 0.0, 0.0], size: large.label(), kind: "pipe" },
            Port { name: "small", at: [h, 0.0, 0.0], out: [1.0, 0.0, 0.0], size: small.label(), kind: "pipe" },
        ],
        along: Along::X,
        length: h,
    }
}

/// A cap, its weld end at the origin, along +X.
pub fn cap(p: &Pipe) -> Part {
    let (h, ro, w) = (p.size.cap, p.od() / 2.0, p.wall());
    // Half an ellipse, from the rim to the axis.
    let deep = (p.od() / 4.0).min(h - w - 1.0);
    let arc = |r: f64, d: f64, x: f64| (0..=12).map(move |k| {
        let (s, c) = (std::f64::consts::FRAC_PI_2 * k as f64 / 12.0).sin_cos();
        [x + d * s, r * c.max(0.0)]
    });
    let mut outline: Vec<[f64; 2]> = vec![[0.0, ro - w], [0.0, ro]];
    outline.extend(arc(ro, deep, h - deep).filter(|q| q[0] > 0.0));
    outline.extend(arc(ro - w, deep, h - deep - w).collect::<Vec<_>>().into_iter().rev().filter(|q| q[0] > 0.0));
    Part {
        name: format!("Cap {}", p.full()),
        steps: lathe(&outline),
        ports: vec![Port { name: "pipe", at: [0.0; 3], out: [-1.0, 0.0, 0.0], size: p.label(), kind: "pipe" }],
        along: Along::X,
        length: h,
    }
}

/// An equal tee from the origin along +Z, its branch along +X.
pub fn tee(p: &Pipe) -> Part {
    let c = p.size.tee;
    let out = |name, at, out| Port { name, at, out, size: p.label(), kind: "pipe" };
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
    }
}

/// A flange's plate standing square to `axis` from `from` on, its raised
/// face at the far side (`up`) or the near one.
fn plate(steps: &mut Vec<Value>, name: &str, plane: &str, center: [f64; 2], from: f64, f: &Flange) {
    let on = if from.abs() < 1e-9 {
        plane.to_string()
    } else {
        let on = format!("{name} plane");
        steps.push(json!({"tool": "reference_plane", "args": {"base": plane, "offset": round(from), "name": on}}));
        on
    };
    let mut all = vec![circle([0.0; 2], f.od)];
    all.extend(bolt_circle(f));
    for e in &mut all {
        let c = [e["center"][0].as_f64().unwrap_or(0.0) + center[0], e["center"][1].as_f64().unwrap_or(0.0) + center[1]];
        e["center"] = json!(c.map(round));
    }
    steps.push(json!({"tool": "create_sketch", "args": {"plane": on, "name": name, "entities": all}}));
    steps.push(json!({"tool": "extrude", "args": {"sketch": name, "depth": round(f.t - RAISED)}}));
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Valve {
    Gate,
    Ball,
    Check,
}

/// A flanged valve from the origin along +Z, its handle toward +X.
pub fn valve(p: &Pipe, kind: Valve) -> Part {
    let (f, l, od) = (p.flange(), p.valve(), p.od());
    let mid = l / 2.0;
    let mut s = vec![];
    plate(&mut s, "Inlet flange", "front", [0.0; 2], RAISED, f);
    plate(&mut s, "Outlet flange", "front", [0.0; 2], l - f.t, f);
    s.push(cylinder([0.0; 3], "z", raised(f), RAISED, false));
    s.push(cylinder([0.0, 0.0, l - RAISED], "z", raised(f), RAISED, false));
    let body = (od * 1.5).min(raised(f));
    s.push(cylinder([0.0, 0.0, f.t], "z", body, l - 2.0 * f.t, false));
    let wide = (l - 2.0 * f.t - 4.0).min(od * 1.3);
    let top = f.od * 0.5 + od * 0.4;
    let name = match kind {
        Valve::Gate => {
            s.push(cylinder([0.0, 0.0, mid], "x", wide, top, false));
            s.push(cylinder([top, 0.0, mid], "x", (od * 0.25).max(8.0), od * 0.9 + 20.0, false));
            s.push(cylinder([top + od * 0.7, 0.0, mid], "x", f.od * 0.8, (od * 0.12).max(6.0), false));
            "Gate valve"
        }
        Valve::Ball => {
            let t = (od * 0.14).max(6.0);
            s.push(cylinder([0.0, 0.0, mid], "x", (wide * 0.6).max(10.0), top, false));
            s.push(boxed([top, -od * 0.2, mid - od * 0.2], [t, od * 0.4, l * 0.5 + od * 1.8]));
            "Ball valve"
        }
        Valve::Check => {
            s.push(cylinder([0.0, 0.0, mid], "x", wide, od * 1.05, false));
            s.push(cylinder([od * 1.05, 0.0, mid], "x", (l - 2.0 * f.t - 1.0).min(wide * 1.25), (od * 0.2).max(6.0), false));
            "Check valve"
        }
    };
    s.push(cylinder([0.0; 3], "z", p.bore(), l, true));
    s.push(color([0.2, 0.36, 0.58]));
    let end = |name, z: f64, out| Port { name, at: [0.0, 0.0, z], out: [0.0, 0.0, out], size: p.label(), kind: "flange" };
    Part { name: format!("{name} {} {}", p.label(), p.rating()), steps: s, ports: vec![end("in", 0.0, -1.0), end("out", l, 1.0)], along: Along::Z, length: l }
}

/// An end suction pump, its shaft along X through the origin, up is +Y.
/// `length` is how high the shaft is.
pub fn pump(p: &Pipe) -> Part {
    let (f, od) = (p.flange(), p.od());
    let d = (2.6 * od + 60.0).max(f.od * 1.15);
    let w = 1.1 * od + 30.0;
    let (sx, dy) = (w / 2.0 + f.t + 0.8 * od, d / 2.0 + f.t + 0.6 * od);
    let h = (d / 2.0 + 40.0).ceil();
    let long = d * 1.15;
    let back = -w / 2.0 - 60.0 - long;
    let mut s = vec![
        cylinder([-w / 2.0, 0.0, 0.0], "x", d, w, false),
        cylinder([0.0; 3], "x", od, sx, false),
        cylinder([0.0; 3], "y", od, dy, false),
        cylinder([-w / 2.0 - 60.0, 0.0, 0.0], "x", d * 0.3, 60.0, false),
        cylinder([back, 0.0, 0.0], "x", d * 0.72, long, false),
        boxed([back, -h, -d * 0.4], [w / 2.0 - back, 15.0, d * 0.8]),
        boxed([-w * 0.3, -h, -d * 0.2], [w * 0.6, h, d * 0.4]),
        boxed([back + long * 0.2, -h, -d * 0.25], [long * 0.6, h, d * 0.5]),
    ];
    plate(&mut s, "Suction flange", "right", [0.0; 2], sx - f.t, f);
    s.push(cylinder([sx - RAISED, 0.0, 0.0], "x", raised(f), RAISED, false));
    plate(&mut s, "Discharge flange", "top", [0.0; 2], dy - f.t, f);
    s.push(cylinder([0.0, dy - RAISED, 0.0], "y", raised(f), RAISED, false));
    s.push(cylinder([0.0; 3], "x", p.bore(), sx, true));
    s.push(cylinder([0.0; 3], "y", p.bore(), dy, true));
    s.push(color([0.18, 0.45, 0.38]));
    let port = |name, at, out| Port { name, at, out, size: p.label(), kind: "flange" };
    Part {
        name: format!("Pump {} {}", p.label(), p.rating()),
        steps: s,
        ports: vec![port("suction", [sx, 0.0, 0.0], [1.0, 0.0, 0.0]), port("discharge", [0.0, dy, 0.0], [0.0, 1.0, 0.0])],
        along: Along::X,
        length: h,
    }
}

/// A tank standing on the origin, up is +Y, its nozzles along +X.
pub fn tank(p: &Pipe) -> Part {
    let (f, od) = (p.flange(), p.od());
    let d = (6.0 * od + 200.0).max(2.0 * f.od).round();
    let h = (1.8 * d).round();
    let (low, high) = ((f.od / 2.0 + 60.0).round(), (h - f.od / 2.0 - 60.0).round());
    let end = d / 2.0 + f.t + od.max(60.0);
    let wall = 5.0;
    let mut s = vec![cylinder([0.0; 3], "y", d, h, false)];
    for (name, y) in [("Outlet flange", low), ("Inlet flange", high)] {
        s.push(cylinder([0.0, y, 0.0], "x", od, end, false));
        plate(&mut s, name, "right", [0.0, y], end - f.t, f);
        s.push(cylinder([end - RAISED, y, 0.0], "x", raised(f), RAISED, false));
    }
    s.push(cylinder([0.0, wall, 0.0], "y", d - 2.0 * wall, h - 2.0 * wall, true));
    for y in [low, high] {
        s.push(cylinder([0.0, y, 0.0], "x", p.bore(), end, true));
    }
    s.push(color([0.72, 0.75, 0.78]));
    let port = |name, y| Port { name, at: [end, y, 0.0], out: [1.0, 0.0, 0.0], size: p.label(), kind: "flange" };
    Part { name: format!("Tank {} {}", p.label(), p.rating()), steps: s, ports: vec![port("outlet", low), port("inlet", high)], along: Along::X, length: 0.0 }
}

/// Up beside `u`, turned round it.
pub fn side(u: V, deg: f64) -> V {
    turned(beside(u), u, deg)
}
