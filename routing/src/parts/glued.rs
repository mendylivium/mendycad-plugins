//! Glued fittings: a pipe goes into the socket of each, up to a stop. All of
//! them lie along X from a stop, so that a cut length is the distance from
//! the origin of one, or its end, to the next.

use super::*;
use crate::sizes::{Glue, Socket};

pub(super) const GREY: V = [0.36, 0.39, 0.42];
const RING: V = [0.16, 0.17, 0.18];
/// The balls at a bend are this much larger than the tubes that meet there:
/// where they would only touch, a plug could be left in the bore.
const MORE: f64 = 0.05;
const UNGLUED: &str = "This is not a glued pipe.";

fn glue(p: &Pipe) -> Result<&'static Glue, String> {
    p.glue().ok_or_else(|| UNGLUED.to_string())
}

pub fn paint_pipe(steps: &mut Vec<Value>) {
    steps.push(color(GREY));
}

fn socket(name: &'static str, at: V, out: V, p: &Pipe) -> Port {
    Port { name, at, out, size: p.label(), kind: "socket", thick: 0.0 }
}

/// Turned from an outline of (along, radius) about a line through `at` in
/// this direction, both on the plane of X and Z.
pub(super) fn tube(name: &str, at: [f64; 2], dir: [f64; 2], o: &Outline, cut: bool) -> [Value; 2] {
    // (The sketch looks down on them: its Y is -Z.)
    let (at, dir) = ([at[0], -at[1]], [dir[0], -dir[1]]);
    let mut all = drawn(o, |[a, r]| [at[0] + a * dir[0] - r * dir[1], at[1] + a * dir[1] + r * dir[0]]);
    all.push(json!({"type": "line", "from": fine(at), "to": fine([at[0] + 10.0 * dir[0], at[1] + 10.0 * dir[1]]), "construction": true}));
    let sketch = format!("{name} section");
    [
        json!({"tool": "create_sketch", "args": {"plane": "top", "name": sketch, "entities": all}}),
        json!({"tool": "revolve", "args": {"sketch": sketch, "angle_deg": 360, "cut": cut, "name": name}}),
    ]
}

/// The bead round the mouth of a socket: how long, and its radius.
pub(super) fn bead(s: &Socket) -> (f64, f64) {
    ((s.depth() * 0.16).clamp(2.5, 12.0), s.out / 2.0 * 1.025 + 0.8)
}

/// A socket from the center of its fitting outward: what it adds.
fn outside(s: &Socket) -> Outline {
    let (r, (long, high)) = (s.out / 2.0, bead(s));
    rounded(&[[0.0, 0.0, 0.0], [0.0, r, 0.0], [s.mouth - long, r, 0.0], [s.mouth - long, high, 0.7], [s.mouth, high, 0.7], [s.mouth, 0.0, 0.0]])
}

/// And what it takes away: the bore, and wider where the pipe goes in.
pub(super) fn inside(s: &Socket, p: &Pipe) -> Outline {
    let (b, r) = (p.bore() / 2.0, p.od() / 2.0);
    rounded(&[[0.0, 0.0, 0.0], [0.0, b, 0.0], [s.stop, b, 0.0], [s.stop, r, 0.0], [s.mouth + 2.0, r, 0.0], [s.mouth + 2.0, 0.0, 0.0]])
}

/// Sockets that meet at a point, in these directions.
fn joined(at: f64, sockets: &[(&str, [f64; 2], Socket)], p: &Pipe, heel: bool) -> Vec<Value> {
    let ball = |r: f64| Outline { start: [-r, 0.0], segs: vec![Seg::Arc([0.0; 2], [0.0, r]), Seg::Arc([0.0; 2], [r, 0.0]), Seg::Line([-r, 0.0])] };
    let mut s = vec![];
    for (n, d, k) in sockets {
        s.extend(tube(n, [at, 0.0], *d, &outside(k), false));
    }
    if heel {
        s.extend(tube("Heel", [at, 0.0], [1.0, 0.0], &ball(sockets[0].2.out / 2.0 + MORE), false));
        s.extend(tube("Heel bore", [at, 0.0], [1.0, 0.0], &ball(p.bore() / 2.0 + MORE), true));
    }
    for (n, d, k) in sockets {
        s.extend(tube(&format!("{n} bore"), [at, 0.0], *d, &inside(k, p), true));
    }
    s.push(color(GREY));
    s
}

/// 90° or 45°, bending toward +Z.
pub fn elbow(p: &Pipe, angle: f64) -> Result<Part, String> {
    let g = glue(p)?;
    let half = (angle - 45.0).abs() < 0.1;
    let k = if half { g.elbow45 } else { g.elbow90 };
    let (s, c) = if half { (0.5f64.sqrt(), 0.5f64.sqrt()) } else { (1.0, 0.0) };
    Ok(Part {
        name: format!("Elbow {} {}°", p.full(), if half { 45 } else { 90 }),
        steps: joined(k.stop, &[("Inlet", [-1.0, 0.0], k), ("Outlet", [c, s], k)], p, true),
        ports: vec![socket("in", [0.0; 3], [-1.0, 0.0, 0.0], p), socket("out", [k.stop * (1.0 + c), 0.0, k.stop * s], [c, 0.0, s], p)],
        along: Along::X,
        length: k.stop,
        code: p.code(if half { "elbow45" } else { "elbow90" }, ""),
    })
}

/// Equal, its branch toward +Z.
pub fn tee(p: &Pipe) -> Result<Part, String> {
    let k = glue(p)?.tee;
    Ok(Part {
        name: format!("Tee {}", p.full()),
        steps: joined(k.stop, &[("Inlet", [-1.0, 0.0], k), ("Outlet", [1.0, 0.0], k), ("Branch", [0.0, 1.0], k)], p, false),
        ports: vec![socket("in", [0.0; 3], [-1.0, 0.0, 0.0], p), socket("out", [2.0 * k.stop, 0.0, 0.0], [1.0, 0.0, 0.0], p), socket("branch", [k.stop, 0.0, k.stop], [0.0, 0.0, 1.0], p)],
        along: Along::X,
        length: 2.0 * k.stop,
        code: p.code("tee", ""),
    })
}

/// The socket of a fitting that is only one, with its stop `stop` from the center.
fn plain(g: &Glue, stop: f64) -> Socket {
    Socket { stop, mouth: stop + g.elbow90.depth(), out: g.elbow90.out }
}

pub fn coupling(p: &Pipe) -> Result<Part, String> {
    let g = glue(p)?;
    let k = plain(g, g.rib / 2.0);
    Ok(Part {
        name: format!("Coupling {}", p.full()),
        steps: joined(k.stop, &[("Inlet", [-1.0, 0.0], k), ("Outlet", [1.0, 0.0], k)], p, false),
        ports: vec![socket("in", [0.0; 3], [-1.0, 0.0, 0.0], p), socket("out", [g.rib, 0.0, 0.0], [1.0, 0.0, 0.0], p)],
        along: Along::X,
        length: g.rib,
        code: p.code("coupling", ""),
    })
}

/// How far a pipe is wider than itself in its own socket, inside and
/// outside, and how long the cone behind that is.
fn bell(p: &Pipe) -> (f64, f64, f64) {
    let (loose, thick) = (0.15, 0.95 * p.wall());
    (loose, loose + thick, 2.2 * (loose + thick))
}

/// From the mouth of the socket of a pipe to where it is a plain pipe.
pub fn flared(p: &Pipe) -> f64 {
    p.glue().map_or(0.0, |g| g.socket + bell(p).2)
}

/// A pipe with a socket, as it is sold: from the mouth of that to the other
/// end, which has a chamfer to go into the next one. `length` is all of it.
pub fn socketed(p: &Pipe, length: f64) -> Result<Part, String> {
    let g = glue(p)?;
    let (r, e, deep) = (p.od() / 2.0, p.wall(), g.socket);
    let (inside, outside, cone) = bell(p);
    // Of 15°, up to half of the wall.
    let (less, long) = (e / 2.0, e / 2.0 / 15f64.to_radians().tan());
    if length < deep + cone + long + 1.0 {
        return Err(format!("A pipe of {} mm is too short for its socket.", round(length)));
    }
    let o = rounded(&[
        [0.0, r + inside, 0.0],
        [0.0, r + outside, 0.0],
        [deep, r + outside, 0.0],
        [deep + cone, r, 0.0],
        [length - long, r, 0.0],
        [length, r - less, 0.0],
        [length, r - e, 0.0],
        [deep + cone, r - e, 0.0],
        [deep, r + inside, 0.0],
    ]);
    let mut steps = turn("Pipe", Axis::X(0.0), &o, false).to_vec();
    steps.push(color(GREY));
    Ok(Part { name: format!("Pipe with socket {} L{}", p.full(), round((length * 100.0).round() / 100.0)), steps, ports: vec![], along: Along::X, length, code: p.code("pipe", "") })
}

/// What a pipe with a socket weighs.
pub fn weight(p: &Pipe, length: f64) -> f64 {
    let (inside, outside, _) = bell(p);
    let r = p.od() / 2.0;
    let ring = |out: f64, bore: f64| std::f64::consts::PI * (out * out - bore * bore);
    let more = ring(r + outside, r + inside) - ring(r, r - p.wall());
    mass(p, length) + p.glue().map_or(0.0, |g| g.density * more * (g.socket + bell(p).2 / 2.0))
}

pub fn cap(p: &Pipe) -> Result<Part, String> {
    let g = glue(p)?;
    let (r, (long, high)) = (g.elbow90.out / 2.0, bead(&g.elbow90));
    let (deep, thick) = (g.elbow90.depth(), (g.elbow90.out - p.od()) / 2.0 + g.rib / 2.0);
    let o = rounded(&[[0.0, 0.0, 0.0], [0.0, p.od() / 2.0, 0.0], [-deep, p.od() / 2.0, 0.0], [-deep, high, 0.7], [long - deep, high, 0.7], [long - deep, r, 0.0], [thick, r, thick], [thick, 0.0, 0.0]]);
    let mut steps = turn("Cap", Axis::X(0.0), &o, false).to_vec();
    steps.push(color(GREY));
    Ok(Part { name: format!("Cap {}", p.full()), steps, ports: vec![socket("in", [0.0; 3], [-1.0, 0.0, 0.0], p)], along: Along::X, length: thick, code: p.code("cap", "") })
}

/// A bush in a socket of the large size, from its stop on: the smaller pipe
/// goes into it.
pub fn bush(large: &Pipe, small: &Pipe) -> Result<Part, String> {
    let (deep, less) = (glue(large)?.elbow90.depth(), glue(small)?.elbow90.depth());
    let stop = deep - less;
    let (ro, ri, b) = (large.od() / 2.0, small.od() / 2.0, small.bore() / 2.0);
    if stop < 1.0 || ro - ri < 1.5 {
        return Err(format!("There is no reducing bush from {} to {}.", large.label(), small.label()));
    }
    let o = rounded(&[[0.0, b, 0.0], [0.0, ro, 0.0], [deep, ro, 0.0], [deep, ri, 0.0], [stop, ri, 0.0], [stop, b, 0.0]]);
    let mut steps = turn("Bush", Axis::X(0.0), &o, false).to_vec();
    steps.push(color(GREY));
    Ok(Part { name: format!("Reducing bush PVC-U {} to {}", large.label(), small.label()), steps, ports: vec![socket("small", [stop, 0.0, 0.0], [1.0, 0.0, 0.0], small)], along: Along::X, length: stop, code: large.code("bush", small.label()) })
}

/// A coupling of two sizes: from the stop of the small pipe to that of the
/// large one.
pub fn reducer(large: &Pipe, small: &Pipe) -> Result<Part, String> {
    let (l, s) = (glue(large)?, glue(small)?);
    let (rl, rs, rib) = (l.elbow90.out / 2.0, s.elbow90.out / 2.0, l.rib);
    let (dl, ds) = (l.elbow90.depth(), s.elbow90.depth());
    if rl <= rs {
        return Err(format!("There is no reducer from {} to {}.", large.label(), small.label()));
    }
    let slope = ((rl - rs) * 0.8 + 1.0).min(ds * 0.8);
    let (ol, os, b) = (large.od() / 2.0, small.od() / 2.0, small.bore() / 2.0);
    let o = rounded(&[[-ds, os, 0.0], [-ds, rs, 1.0], [-slope, rs, 3.0], [0.0, rl, 3.0], [rib + dl, rl, 1.0], [rib + dl, ol, 0.0], [rib, ol, 0.0], [rib, b, 0.0], [0.0, b, 0.0], [0.0, os, 0.0]]);
    let mut steps = turn("Reducer", Axis::X(0.0), &o, false).to_vec();
    steps.push(color(GREY));
    Ok(Part {
        name: format!("Reducer PVC-U {} to {}", large.label(), small.label()),
        steps,
        ports: vec![socket("small", [0.0; 3], [-1.0, 0.0, 0.0], small), socket("large", [rib, 0.0, 0.0], [1.0, 0.0, 0.0], large)],
        along: Along::X,
        length: rib,
        code: large.code("reducer", small.label()),
    })
}

/// How thick the collar of a flange adapter is.
fn collar(p: &Pipe) -> f64 {
    round((5.2 + 0.0675 * p.od()).round())
}

/// What the bolts go through: the collar and the loose ring behind it.
pub fn clamped(p: &Pipe) -> f64 {
    collar(p) + p.flange().t
}

/// A flange adapter: a collar with a socket, its face at the origin, and a
/// loose ring behind it that is bolted to the other flange.
pub fn adapter(p: &Pipe) -> Result<Part, String> {
    let g = glue(p)?;
    let dn = g.flange.ok_or_else(|| format!("There is no flange adapter for {}: its flange is not in ranges/pvc-u.json.", p.label()))?;
    let (f, t, r) = (p.flange(), collar(p), g.elbow90.out / 2.0);
    let (end, (long, high)) = (g.rib + g.elbow90.depth(), bead(&g.elbow90));
    let rc = (p.od() * 0.65 + 4.0).min(raised(f) / 2.0).max(r + 3.0);
    let o = rounded(&[[0.0, p.bore() / 2.0, 0.0], [0.0, rc, 0.0], [t, rc, 0.8], [t, r, 0.0], [end - long, r, 0.0], [end - long, high.min(r + 0.9), 0.0], [end, high.min(r + 0.9), 0.0], [end, p.od() / 2.0, 0.0], [g.rib, p.od() / 2.0, 0.0], [g.rib, p.bore() / 2.0, 0.0]]);
    let ring = rounded(&[[t, r + 1.0, 0.0], [t, f.od / 2.0, EDGE], [t + f.t, f.od / 2.0, EDGE], [t + f.t, r + 1.0, EDGE]]);
    let mut steps = turn("Collar", Axis::X(0.0), &o, false).to_vec();
    steps.extend(own(turn("Loose ring", Axis::X(0.0), &ring, false)));
    steps.extend(holes("Bolt holes", "right", [0.0; 2], t, f));
    steps.extend([color(GREY), paint("Loose ring", RING)]);
    Ok(Part {
        name: format!("Flange adapter PVC-U {} {dn} PN16", p.label()),
        steps,
        ports: vec![Port { name: "face", at: [0.0; 3], out: [-1.0, 0.0, 0.0], size: dn, kind: "flange", thick: clamped(p) }, socket("pipe", [g.rib, 0.0, 0.0], [1.0, 0.0, 0.0], p)],
        along: Along::X,
        length: g.rib,
        code: p.code("flange", ""),
    })
}

/// From the stop at the inlet of a valve to its middle, and from there to
/// the stop at the outlet.
pub fn valve_reach(p: &Pipe) -> Result<[f64; 2], String> {
    let v = glue(p)?.valve.ok_or_else(|| format!("There is no ball valve for {} in ranges/pvc-u.json.", p.label()))?;
    Ok([v[0], v[1]])
}

/// A ball valve with a union nut on each side, its handle up.
pub fn valve(p: &Pipe) -> Result<Part, String> {
    let g = glue(p)?;
    let [a, b] = valve_reach(p)?;
    let [_, _, wide, high] = g.valve.unwrap_or_default();
    let (deep, r, nut) = (g.elbow90.depth(), g.elbow90.out / 2.0, wide / 2.0);
    let all = a + b + 2.0 * deep;
    let (half, thick, body) = (all * 0.17, all * 0.17, (nut * 0.86).max(r + 1.0));
    let end = [-deep, a + b + deep];
    let o = rounded(&[[end[0], 0.0, 0.0], [end[0], r, 1.0], [a - half - thick * 0.5, r, 0.0], [a - half - thick * 0.5, body, 0.0], [a + half + thick * 0.5, body, 0.0], [a + half + thick * 0.5, r, 0.0], [end[1], r, 1.0], [end[1], 0.0, 0.0]]);
    let mut s = turn("Body", Axis::X(0.0), &o, false).to_vec();
    let ribbed = |r: f64| vec![json!({"type": "polygon", "center": [0, 0], "diameter": round(2.0 * r), "sides": 12})];
    s.extend(block("Union nut", "right", ribbed(nut), a - half - thick, thick));
    s.extend(block("Union nut behind", "right", ribbed(nut), a + half, thick));
    // The bonnet, and the handle on it, along the pipe as it is open.
    let bar = ((high - nut) * 0.5).clamp(5.0, 26.0);
    let top = (body + (high - body) * 0.35).min(high - bar);
    s.extend(turn("Bonnet", Axis::Y(a), &rounded(&[[0.0, 0.0, 0.0], [0.0, nut * 0.34, 0.0], [top, nut * 0.34, EDGE], [top, 0.0, 0.0]]), false));
    let bore = rounded(&[[end[0] - 1.0, 0.0, 0.0], [end[0] - 1.0, p.od() / 2.0, 0.0], [0.0, p.od() / 2.0, 0.0], [0.0, p.bore() / 2.0, 0.0], [a + b, p.bore() / 2.0, 0.0], [a + b, p.od() / 2.0, 0.0], [end[1] + 1.0, p.od() / 2.0, 0.0], [end[1] + 1.0, 0.0, 0.0]]);
    s.extend(turn("Bore", Axis::X(0.0), &bore, true));
    let (long, foot, e) = (all * 0.4, nut * 0.3, bar * 0.45);
    let handle = rounded(&[[a - foot, top, 0.0], [a - foot, high - bar, e], [a - long, high - bar * 0.8, e * 0.7], [a - long, high, e * 0.7], [a + long, high, e * 0.7], [a + long, high - bar * 0.8, e * 0.7], [a + foot, high - bar, e], [a + foot, top, 0.0]]);
    s.extend(own(slab("Handle", &handle, nut * 0.36)));
    s.extend([color(GREY), paint("Handle", RED)]);
    Ok(Part {
        name: format!("Union ball valve PVC-U {}", p.label()),
        steps: s,
        ports: vec![socket("in", [0.0; 3], [-1.0, 0.0, 0.0], p), socket("out", [a + b, 0.0, 0.0], [1.0, 0.0, 0.0], p)],
        along: Along::Up,
        length: a + b,
        code: p.code("valve", ""),
    })
}
