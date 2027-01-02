//! Routes and fittings with glued joints.

use crate::parts::{self, Part, Placed, glued, side};
use crate::path::{V, add};
use crate::sizes::Pipe;
use crate::{Spot, join, joint, size_of, sized, strange, text};
use serde_json::Value;

/// Two sockets that face each other need a pipe at least this long.
pub fn between(p: &Pipe) -> f64 {
    p.glue().map_or(0.0, |g| 2.0 * g.elbow90.depth())
}

/// A piece at the end of a route: whether it is turned round, and from where
/// on it is.
type Piece = (Part, bool, f64);

/// What stands at an end of the route, from the point inwards: a flange
/// adapter, and what leads from the size of the port to that of the pipe.
pub fn end_pieces(spot: &Spot, last: bool, flange: bool, pipe: &Pipe, reduce: bool, gasket: f64) -> Result<(Vec<Piece>, f64), String> {
    let own = size_of(spot, pipe.standard).filter(|_| reduce).unwrap_or(*pipe);
    let mut out: Vec<Piece> = vec![];
    let mut at = if flange { spot.gap(gasket) } else { -spot.depth };
    if flange {
        let mut a = glued::adapter(&own)?;
        a.ports.retain(|p| p.name == "face" && !spot.port);
        for q in &mut a.ports {
            q.name = if last { "end" } else { "start" };
        }
        let l = a.length;
        out.push((a, false, at));
        at += l;
    }
    if own.size.dn != pipe.size.dn {
        let socket = flange || spot.socket;
        let (mut r, turned) = if own.od() > pipe.od() {
            if socket { (glued::bush(&own, pipe)?, false) } else { (glued::reducer(&own, pipe)?, true) }
        } else {
            if socket {
                let nipple = parts::pipe(&own, between(&own));
                let l = nipple.length;
                out.push((nipple, false, at));
                at += l;
            }
            (glued::reducer(pipe, &own)?, false)
        };
        r.ports.clear();
        let l = r.length;
        out.push((r, turned, at));
        at += l;
    }
    Ok((out, at))
}

/// A pipe has a cut length, also where it is a part of an end.
pub fn measured(mut p: Placed, pipe: &Pipe) -> Placed {
    if p.part.name.starts_with("Pipe ") {
        p.cut = Some((p.part.length, parts::mass(pipe, p.part.length)));
        p.size = pipe.short();
    }
    p
}

/// A fitting on a port, the end of a pipe or a point.
pub fn fitting(i: &Value, at: &Spot, pipe: &Pipe) -> Result<(Vec<Placed>, String), String> {
    let kind = Some(text(i, "glued_type")).filter(|t| !t.is_empty()).unwrap_or(text(i, "type"));
    let u = at.out.unwrap_or([0.0, 1.0, 0.0]);
    let turn = i["turn"].as_f64().unwrap_or(0.0);
    let mut out: Vec<Placed> = vec![];
    // (Its stop, where the port is at the mouth.)
    let mut p = if at.socket { add(at.at, u, -at.depth) } else { at.at };
    let flange = kind.starts_with("Flange") || kind.ends_with("flange");
    let mut socket = at.socket;
    if at.flanged {
        let mut a = glued::adapter(pipe)?;
        let l = a.length;
        a.ports.retain(|q| flange && q.name == "pipe");
        if at.port {
            let j = joint(i);
            join(&mut out, "", pipe, j, (p, u, side(u, 0.0)), [at.thick, Some(glued::clamped(pipe))], false)?;
            p = add(p, u, j.gasket);
        }
        out.push(Placed::new(if flange { "body" } else { "flange" }, a, p, u, side(u, 0.0)));
        (p, socket) = (add(p, u, l), true);
    }
    if !(flange && at.flanged) {
        let second = || {
            let list = crate::sizes::all(pipe.standard).unwrap_or_default();
            let place = list.iter().position(|s| s.dn == pipe.size.dn).unwrap_or(0);
            let next = list.get(if place > 0 { place - 1 } else { 1 }).and_then(|s| Pipe::of(s.dn, pipe.standard));
            let told = Some(text(i, "glued_second")).filter(|t| !t.is_empty()).unwrap_or(text(i, "second"));
            sized(told, pipe.standard).filter(|q| q.size.dn != pipe.size.dn).or(next).ok_or("Choose the second size.")
        };
        // A bush goes into the socket itself, all else onto a pipe.
        let mut nipple = socket;
        let (mut part, back): (Part, bool) = match kind {
            k if k.starts_with("Elbow") => (glued::elbow(pipe, if k.contains("45") { 45.0 } else { 90.0 })?, false),
            "Tee" => (glued::tee(pipe)?, false),
            "Coupling" => (glued::coupling(pipe)?, false),
            "Cap" => (glued::cap(pipe)?, false),
            "Ball valve" => (glued::valve(pipe)?, false),
            _ if flange => (glued::adapter(pipe)?, true),
            "Reducer" => {
                let other = second()?;
                if other.od() > pipe.od() {
                    (glued::reducer(&other, pipe)?, false)
                } else if let Some(b) = socket.then(|| glued::bush(pipe, &other)) {
                    nipple = false;
                    (b?, false)
                } else {
                    (glued::reducer(pipe, &other)?, true)
                }
            }
            k => return Err(format!("There is no {} among the glued fittings: elbows, tee, ball valve, reducer, coupling, cap and flange adapter.", k.to_lowercase())),
        };
        if nipple {
            let l = between(pipe);
            out.push(measured(Placed::new("nipple", parts::pipe(pipe, l), p, u, side(u, 0.0)), pipe));
            p = add(p, u, l);
        }
        // Its port on this side is taken.
        if at.port {
            let near = if flange { "pipe" } else if back { "large" } else if part.ports.iter().any(|q| q.name == "in") { "in" } else { "small" };
            if !part.name.starts_with("Reducing bush") {
                part.ports.retain(|q| q.name != near);
            }
        }
        let (p, u): (V, V) = if back { (add(p, u, part.length), u.map(|x| -x)) } else { (p, u) };
        out.push(Placed::new("body", part, p, u, side(u, turn)));
    }
    let told = out.iter().find(|p| p.tag == "body").map(|p| p.part.name.clone()).unwrap_or_default();
    let missing = strange(at, pipe.standard).map(|n| format!(". Warning: the port here is {n}, which is not a size of PVC-U")).unwrap_or_default();
    Ok((out, told + &missing))
}
