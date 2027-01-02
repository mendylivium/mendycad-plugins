//! A saddle clamp: two halves bolted round a pipe, which is only drilled and
//! not cut, with a branch on the upper one.

use super::glued::{GREY, bead, inside, tube};
use super::*;
use crate::sizes::Socket;

const COATED: V = [0.13, 0.3, 0.55];

/// The sizes a clamp on this pipe is made for: those clearly smaller.
pub fn fits(p: &Pipe, branch: &Pipe) -> bool {
    branch.od() <= p.od() * 0.75
}

/// Along X from its near side, the branch toward +Z.
pub fn saddle(p: &Pipe, b: &Pipe) -> Part {
    let r = p.od() / 2.0;
    let (thick, d) = (3.0 + 0.05 * p.od(), if p.od() < 75.0 { 8.0 } else if p.od() < 125.0 { 10.0 } else { 12.0 });
    let outer = r + thick;
    let glue = b.glue();
    let wide = glue.map_or(b.od(), |g| g.elbow90.out);
    let w = round((wide * 1.5).max(p.od() * 0.6).max(5.0 * d).round());
    let (mid, ear, flap) = (w / 2.0, 2.3 * d, 4.0 + 0.6 * d);
    let mut s = turn("Clamp", Axis::X(0.0), &rounded(&[[0.0, 0.0, 0.0], [0.0, outer, EDGE], [w, outer, EDGE], [w, 0.0, 0.0]]), false).to_vec();
    // The boss, wide at its foot, and the socket or the stub on it.
    let foot = (wide / 2.0 + 6.0).min(mid - 1.0).min(outer * 0.9);
    let neck = outer + 5.0;
    let (branch, bore, stop, kind) = match glue {
        Some(g) => {
            let k = Socket { stop: neck, mouth: neck + g.elbow90.depth(), out: g.elbow90.out };
            let (long, high) = bead(&k);
            let o = rounded(&[[0.0, 0.0, 0.0], [0.0, foot, 0.0], [outer + 1.0, foot, 2.0], [neck + 4.0, wide / 2.0, 4.0], [k.mouth - long, wide / 2.0, 0.0], [k.mouth - long, high, 0.7], [k.mouth, high, 0.7], [k.mouth, 0.0, 0.0]]);
            (o, inside(&k, b), k.stop, "socket")
        }
        None => {
            let end = round(neck + b.od().max(30.0));
            let (o, i) = (b.od() / 2.0, b.bore() / 2.0);
            let shape = rounded(&[[0.0, 0.0, 0.0], [0.0, foot, 0.0], [outer + 1.0, foot, 2.0], [neck + 3.0, o, 3.0], [end, o, 0.0], [end, 0.0, 0.0]]);
            (shape, rounded(&[[0.0, 0.0, 0.0], [0.0, i, 0.0], [end + 1.0, i, 0.0], [end + 1.0, 0.0, 0.0]]), end, "pipe")
        }
    };
    s.extend(tube("Branch", [mid, 0.0], [0.0, 1.0], &branch, false));
    let from = outer - thick / 2.0;
    let sides = |half: f64, from: f64, to: f64| vec![json!({"type": "rectangle", "corner": [round(-half), round(from)], "width": round(2.0 * half), "height": round(to - from)}), json!({"type": "rectangle", "corner": [round(-half), round(-to)], "width": round(2.0 * half), "height": round(to - from)})];
    s.extend(block("Ears", "right", sides(flap, from, outer + ear), 0.0, w));
    s.push(cylinder([-1.0, 0.0, 0.0], "x", p.od(), w + 2.0, true));
    s.extend(tube("Branch bore", [mid, 0.0], [0.0, 1.0], &bore, true));
    // Between the halves.
    let mut split = block("Split", "right", sides(0.8, r - 1.0, outer + ear + 1.0), 0.0, w);
    (split[1]["args"]["cut"], split[1]["args"]["reverse"]) = (true.into(), true.into());
    s.extend(split);
    let y = outer + 1.15 * d;
    let at: Vec<[f64; 2]> = [0.2, 0.8].iter().flat_map(|x| [[x * w, y], [x * w, -y]]).collect();
    let hex = || at.iter().map(|c| json!({"type": "polygon", "center": c.map(round), "diameter": round(d * 1.6 / 0.866), "sides": 6})).collect::<Vec<_>>();
    s.extend(own(block("Bolts", "front", at.iter().map(|c| circle(*c, d)).collect(), -flap - 1.2 * d, 2.0 * flap + 2.0 * d)));
    s.extend(own(block("Bolt heads", "front", hex(), flap, 0.65 * d)));
    s.extend(own(block("Nuts", "front", hex(), -flap - 0.8 * d, 0.8 * d)));
    s.push(color(if glue.is_some() { GREY } else { COATED }));
    s.extend(["Bolts", "Bolt heads", "Nuts"].map(|n| paint(n, STEM)));
    Part {
        name: format!("Saddle clamp {} x {}", if glue.is_some() { format!("PVC-U {}", p.label()) } else { p.label().to_string() }, b.label()),
        steps: s,
        ports: vec![Port { name: "branch", at: [mid, 0.0, stop], out: [0.0, 0.0, 1.0], size: b.label(), kind, thick: 0.0 }],
        along: Along::X,
        length: w,
        code: p.code("saddle", b.label()),
    }
}
