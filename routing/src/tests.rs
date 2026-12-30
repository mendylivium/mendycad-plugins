use super::*;

fn port(at: V, out: V, size: &str, kind: &str) -> Value {
    json!({"kind": "port", "point": at, "direction": out, "port": {"name": "p", "size": size, "kind": kind, "depth": 0}})
}

fn free(at: V) -> Value {
    json!({"kind": "free", "point": at})
}

/// Every pipe goes from one piece to the next: the ends of all pieces in
/// line meet, but for the two of the route.
fn joined(r: &Route) {
    let mut ends: Vec<V> = vec![];
    for p in r.pieces.iter().filter(|p| !p.tag.ends_with("bolts")) {
        let l = p.part.length;
        if p.tag.starts_with("elbow") {
            // Its corner's two sides.
            let angle: f64 = p.part.name.split(' ').find_map(|w| w.strip_suffix('°')).unwrap().parse().unwrap();
            ends.extend([p.at, add(add(p.at, p.u, l), turned_to(p, angle), l)]);
        } else {
            ends.extend([p.at, add(p.at, p.u, l)]);
        }
    }
    let alone = ends.iter().enumerate().filter(|(i, a)| !ends.iter().enumerate().any(|(j, b)| *i != j && dist(**a, *b) < 0.01)).count();
    assert_eq!(alone, 2, "{:#?}", r.pieces.iter().map(|p| (&p.tag, p.at, p.u, p.part.length)).collect::<Vec<_>>());
}

fn turned_to(p: &Placed, angle: f64) -> V {
    let (s, c) = angle.to_radians().sin_cos();
    [0, 1, 2].map(|i| p.u[i] * c + p.side[i] * s)
}

const UP: V = [0.0, 1.0, 0.0];

#[test]
fn between_two_flanged_ports() {
    let i = json!({"points": [port([0.0, 200.0, 0.0], UP, "DN50", "flange"), port([1200.0, 500.0, 400.0], [-1.0, 0.0, 0.0], "DN50", "flange")], "size": "As the port", "auto": true});
    let r = route(&i).unwrap();
    assert_eq!(r.pipe.full(), "DN50 60.3 x 3.6");
    joined(&r);
    let tags: Vec<&str> = r.pieces.iter().map(|p| p.tag.as_str()).collect();
    assert!(tags.contains(&"start1") && tags.contains(&"end1") && tags.contains(&"elbow1"), "{tags:?}");
    // Bolted at both, unless it is not wanted.
    assert!(tags.contains(&"startbolts") && tags.contains(&"endbolts"), "{tags:?}");
    let mut j = i.clone();
    j["bolts"] = json!(false);
    assert!(!route(&j).unwrap().pieces.iter().any(|p| p.tag.ends_with("bolts")));
    // The first flange lies on the port, facing it.
    let f = &r.pieces[0];
    assert_eq!((f.at, f.u), ([0.0, 200.0, 0.0], UP));
    // Every solution is sound, and they differ.
    let n = r.way.unwrap().1;
    assert!(n > 3);
    for k in 1..=n {
        let mut j = i.clone();
        j["solution"] = json!(k);
        joined(&route(&j).unwrap());
    }
}

#[test]
fn cut_lengths_add_up() {
    // One corner: 1000 up and 800 across, long elbows of radius 76.
    let i = json!({"points": [free([0.0; 3]), free([0.0, 1000.0, 0.0]), free([800.0, 1000.0, 0.0])], "size": "DN50 (2 in)", "auto": false});
    let r = route(&i).unwrap();
    joined(&r);
    let cuts: Vec<f64> = r.pieces.iter().filter_map(|p| p.cut).map(|c| c.0).collect();
    assert_eq!(cuts, [924.0, 724.0]);
    assert!((r.pieces.iter().filter_map(|p| p.cut).map(|c| c.1).sum::<f64>() - 1.648 * 5.03).abs() < 0.03);
    // With weld gaps, and from stock of 400.
    let mut j = i.clone();
    (j["gap"], j["stock"]) = (json!(2.0), json!(400.0));
    let cuts: Vec<f64> = route(&j).unwrap().pieces.iter().filter_map(|p| p.cut).map(|c| c.0).collect();
    assert_eq!(cuts, [400.0, 400.0, 118.0, 400.0, 320.0]);
    // Its free ends are ports.
    let ends: Vec<(V, V)> = r.pieces.iter().flat_map(|p| p.part.ports.iter().map(|q| p.port(q.name)).collect::<Vec<_>>()).collect();
    assert_eq!(ends.len(), 2);
    assert!(dist(ends[0].0, [0.0; 3]) < 1e-9 && dist(ends[0].1, [0.0, -1.0, 0.0]) < 1e-9, "{ends:?}");
    assert!(dist(ends[1].0, [800.0, 1000.0, 0.0]) < 1e-9 && dist(ends[1].1, [1.0, 0.0, 0.0]) < 1e-9);
}

#[test]
fn valves_and_tees_split_the_pipe() {
    let mut i = json!({"points": [free([0.0; 3]), free([2000.0, 0.0, 0.0])], "size": "DN50", "auto": false, "valves": [free([500.0, 30.0, 5.0])], "tees": [free([1500.0, 30.0, 0.0])]});
    let r = route(&i).unwrap();
    joined(&r);
    let at = |t: &str| r.pieces.iter().find(|p| p.tag == t).unwrap();
    assert_eq!((at("valve1").at, at("tee1").at), ([425.0, 0.0, 0.0], [1436.5, 0.0, 0.0]));
    assert_eq!(r.pieces.iter().filter(|p| p.cut.is_some()).count(), 3);
    // The branch goes up, or as it is turned.
    assert!(dist(at("tee1").port("branch").1, UP) < 1e-9);
    i["branch_turn"] = json!(90.0);
    let r = route(&i).unwrap();
    let b = r.pieces.iter().find(|p| p.tag == "tee1").unwrap().port("branch");
    assert!(dist(b.1, [0.0, 0.0, 1.0]) < 1e-9 && dist(b.0, [1500.0, 0.0, 63.5]) < 1e-9, "{b:?}");
    // Two at one place stand side by side; ten do not fit.
    i["valves"] = json!([free([500.0, 0.0, 0.0]), free([500.0, 0.0, 0.0])]);
    joined(&route(&i).unwrap());
    i["valves"] = json!((0..10).map(|_| free([500.0, 0.0, 0.0])).collect::<Vec<_>>());
    assert!(route(&i).err().unwrap().contains("does not fit"));
}

#[test]
fn ports_of_other_sizes_get_reducers() {
    let i = json!({"points": [port([0.0; 3], [1.0, 0.0, 0.0], "DN80", "flange"), port([1500.0, 0.0, 0.0], [-1.0, 0.0, 0.0], "DN40", "pipe")], "size": "DN50", "auto": true});
    let r = route(&i).unwrap();
    joined(&r);
    let names: Vec<&str> = r.pieces.iter().filter(|p| !p.tag.ends_with("bolts")).map(|p| p.part.name.as_str()).collect();
    assert!(names[0].contains("DN80") && names[1].starts_with("Reducer DN80") && names[2].starts_with("Reducer DN50"), "{names:?}");
    // The large end of the second is toward the pipe.
    let last = r.pieces.iter().find(|p| p.tag == "end1").unwrap();
    assert_eq!((last.at, last.u), ([1423.8, 0.0, 0.0].map(round), [1.0, 0.0, 0.0]));
    assert!(r.told().contains("a reducer was added"));
}

#[test]
fn too_little_room_is_told() {
    let i = json!({"points": [free([0.0; 3]), free([0.0, 50.0, 0.0]), free([800.0, 50.0, 0.0])], "size": "DN50", "auto": false});
    assert!(route(&i).err().unwrap().starts_with("Leg 1 is 50 mm long"));
    assert!(route(&json!({"points": [free([0.0; 3])]})).is_err());
    // Off the port's way, the pipe still leaves it straight.
    let i = json!({"points": [port([0.0; 3], UP, "DN25", "flange"), free([900.0, 600.0, 0.0])], "auto": false});
    joined(&route(&i).unwrap());
}

#[test]
fn fittings_go_on_from_their_port() {
    let types = ["Weld neck flange", "Slip-on flange", "Blind flange", "Gate valve", "Ball valve", "Check valve", "Tee", "Reducer", "Elbow 90°", "Elbow 45°", "Cap"];
    for t in types {
        for (kind, size) in [("flange", "DN50"), ("pipe", "NPS 2"), ("pipe", "DN15")] {
            for std in ["ISO", "ASME Schedule 40", "ASME Schedule 80"] {
                let i = json!({"at": [port([10.0, 20.0, 30.0], [0.0, 0.0, -1.0], size, kind)], "type": t, "standard": std, "size": "DN100"});
                let (p, told) = fitting(&i).unwrap();
                assert!(!told.is_empty() && p.iter().filter(|p| p.tag == "body").count() == 1, "{t}");
                assert!(!told.contains("100"), "{told}");
                // Whatever is open faces on, away from the port.
                for q in p.iter().flat_map(|p| p.part.ports.iter().map(|q| p.port(q.name))) {
                    assert!(q.0[2] < 30.0 && q.1[2] < 0.01, "{t} {kind}: {q:?}");
                }
            }
        }
    }
    assert!(fitting(&json!({"at": [free([0.0; 3])], "type": "Gate valve", "size": "DN40 (1 1/2 in)"})).unwrap().1.contains("DN40"));
}

#[test]
fn lists_and_equipment() {
    let dir = std::env::temp_dir().join(format!("mendy-routing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let inputs = json!({"points": [free([0.0; 3]), free([0.0, 1000.0, 0.0]), free([1000.0, 1000.0, 0.0])], "size": "DN50", "auto": false});
    let mut q = json!({"command": "cutlist", "work_dir": dir, "features": [{"id": 1, "name": "Route1", "command": "route", "inputs": inputs, "suppressed": false}]});
    let a = answer(&q, &mut |_| Value::Null);
    let t = std::fs::read_to_string(dir.join("Cut List.csv")).unwrap();
    assert!(a["message"].as_str().unwrap().starts_with("1848 mm") && t.contains("\"Pipe DN50 60.3 x 3.6\",2,924,"), "{a} {t}");
    std::fs::remove_dir_all(&dir).unwrap();
    q["command"] = json!("list");
    assert!(answer(&q, &mut |_| Value::Null)["panel"]["items"].as_array().unwrap().len() == 3);
    let e = answer(&json!({"command": "equipment", "inputs": {"type": "Pump", "size": "DN50"}, "model": {"components": [{"tag": "equipment1"}]}}), &mut |_| Value::Null);
    let args = &e["edit"]["steps"][0]["args"];
    assert_eq!((args["tag"].as_str(), args["fixed"].as_bool()), (Some("equipment2"), Some(false)));
    // Asked in between.
    let model = json!({"components": [{"name": "Pipe<1>", "tag": "pipe1"}, {"name": "Wall<1>"}]});
    let c = answer(&json!({"command": "check", "model": model}), &mut |v| {
        assert_eq!(v["ask"], "check_interference");
        json!({"answer": 1, "result": {"overlaps": [{"a": "Pipe<1>", "b": "Wall<1>", "volume_mm3": 12.5}]}})
    });
    assert!(c["message"].as_str().unwrap().contains("Pipe<1> and Wall<1>: 12.5"));
}

/// A size Routing does not have is told, not made another.
#[test]
fn an_unknown_size_is_told() {
    let mut i = json!({"points": [port([0.0; 3], [1.0, 0.0, 0.0], "d63", "flange"), port([1500.0, 0.0, 0.0], [-1.0, 0.0, 0.0], "DN50", "flange")], "size": "As the port", "auto": true});
    let e = route(&i).err().unwrap();
    assert!(e.contains("at the start") && e.contains("\"d63\""), "{e}");
    // The user says which: made, with a warning.
    i["size"] = json!("DN50 (2 in)");
    assert!(route(&i).unwrap().told().contains("Warning: the port at the start is d63"));
    let e = fitting(&json!({"at": [port([0.0; 3], UP, "d63", "pipe")], "type": "Gate valve", "size": "DN50"})).err().unwrap();
    assert!(e.contains("\"d63\""), "{e}");
    let rim = json!({"kind": "center", "point": [0, 0, 0], "direction": [1, 0, 0], "radius": 31.5});
    let i = json!({"points": [rim, free([900.0, 0.0, 0.0])]});
    assert!(route(&i).unwrap().told().contains("63 mm across"));
}

fn answered(i: &Value, before: &Value, components: Value) -> Value {
    let r = answer(&json!({"command": "route", "inputs": i, "data": before["edit"]["data"], "feature": {"id": 7}, "model": {"components": components}}), &mut |_| json!({}));
    assert!(r["error"].is_null(), "{r}");
    r
}

fn at(r: &Value, tag: &str) -> V {
    let s = r["edit"]["steps"].as_array().unwrap().iter().find(|s| s["args"]["tag"] == tag).unwrap();
    vector(&s["args"]["position"]).unwrap()
}

/// A valve 400 mm from the tank stays there when the tank is moved, on
/// whichever leg it is; put elsewhere, it is where it was put.
#[test]
fn valves_go_along_with_the_route() {
    let ports = |x: f64| json!([port([x, 300.0, 0.0], [1.0, 0.0, 0.0], "DN50", "flange"), port([3000.0, 300.0, 1500.0], [0.0, 0.0, -1.0], "DN50", "flange")]);
    let mut i = json!({"points": ports(0.0), "auto": true, "solution": 1, "valves": [free([500.0, 300.0, 0.0])], "tees": [free([3000.0, 300.0, 900.0])]});
    let one = answered(&i, &json!({}), json!([]));
    assert_eq!(at(&one, "valve1"), [425.0, 300.0, 0.0]);
    let tee = at(&one, "tee1");
    i["points"] = ports(-1000.0);
    let two = answered(&i, &one, json!([]));
    assert_eq!((at(&two, "valve1"), at(&two, "tee1")), ([-575.0, 300.0, 0.0], tee));
    // The program puts its point there, and it is the same valve.
    let mut j = i.clone();
    j["valves"] = json!([free(vector(&two["edit"]["inputs"]["valves"][0]).unwrap())]);
    assert_eq!(answered(&j, &two, json!([]))["edit"]["steps"], two["edit"]["steps"]);
    // And back again: as it was.
    i["points"] = ports(0.0);
    assert_eq!(answered(&i, &two, json!([]))["edit"], one["edit"]);
    i["valves"] = json!([free([900.0, 300.0, 0.0])]);
    assert_eq!(at(&answered(&i, &one, json!([])), "valve1"), [825.0, 300.0, 0.0]);
}

/// Round what stands between the ports, and told where a pipe goes through.
#[test]
fn past_the_equipment() {
    let mut i = json!({"points": [port([0.0, 300.0, 0.0], [1.0, 0.0, 0.0], "DN50", "flange"), port([2000.0, 300.0, 0.0], [-1.0, 0.0, 0.0], "DN50", "flange")], "auto": true, "solution": 1, "least": 50});
    let block = |x: f64| json!([
        {"id": 3, "name": "Block", "boxes": [[[x, 0, -300], [x + 400.0, 700, 300]]]},
        {"id": 9, "name": "Its own pipe", "feature": 7, "boxes": [[[0, 200, -100], [2000, 400, 100]]]},
    ]);
    let r = answered(&i, &json!({}), block(800.0));
    let path: Vec<V> = r["edit"]["data"]["path"].as_array().unwrap().iter().filter_map(vector).collect();
    assert!(path.len() == 6 && path.iter().all(|p| p[1] >= 300.0) && !r["message"].as_str().unwrap().contains("Warning"), "{path:?} {}", r["message"]);
    // Made again for a valve, it goes the same way; its lists are of it.
    let mut j = i.clone();
    j["valves"] = json!([free(add(path[2], sub(path[3], path[2]), 0.5))]);
    let again = answered(&j, &r, block(800.0));
    assert_eq!(again["edit"]["data"]["path"], r["edit"]["data"]["path"]);
    let m = made(&json!({"features": [{"name": "Route1", "command": "route", "inputs": i, "data": r["edit"]["data"]}]}));
    let cut: f64 = m[0].pipes.iter().map(|p| p.1).sum();
    assert!(r["message"].as_str().unwrap().starts_with(&format!("{} mm", round((cut * 10.0).round() / 10.0))), "{} {cut}", r["message"]);
    // Straight through, as the user wants it.
    i["auto"] = json!(false);
    assert!(answered(&i, &r, block(800.0))["message"].as_str().unwrap().contains("Warning: it seems to run into Block."));
}

/// Elbows nobody sells, and pipes nobody can weld in.
#[test]
fn what_cannot_be_bought_or_made_is_told() {
    let bent = |z: f64| json!({"points": [free([0.0; 3]), free([1000.0, 0.0, 0.0]), free([2000.0, 0.0, z])], "size": "DN50", "auto": false, "least": 50});
    assert!(route(&bent(750.0)).unwrap().told().contains("an elbow of 36.9°"));
    assert!(!route(&bent(1000.0)).unwrap().told().contains("Warning"));
    // From a port to an elbow: a pipe that can be made, or none.
    let two = |least: f64| json!({"points": [port([0.0; 3], UP, "DN50", "flange"), port([1200.0, 900.0, 500.0], UP, "DN50", "flange")], "auto": true, "least": least});
    for least in [0.0, 50.0, 200.0] {
        let r = route(&two(least)).unwrap();
        joined(&r);
        assert!(r.pieces.iter().filter_map(|p| p.cut).all(|c| c.0 > least - 0.01) && !r.told().contains("Warning"), "{least}: {}", r.told());
    }
    // A valve picked next to an elbow, and the end of the stock.
    let i = json!({"points": [free([0.0; 3]), free([1000.0, 0.0, 0.0]), free([1000.0, 0.0, 1000.0])], "size": "DN50", "auto": false, "least": 50, "valves": [free([790.0, 0.0, 0.0])], "stock": 300});
    let r = route(&i).unwrap();
    joined(&r);
    assert!(r.pieces.iter().filter_map(|p| p.cut).all(|c| c.0 > 49.9), "{:?}", r.pieces.iter().filter_map(|p| p.cut).collect::<Vec<_>>());
    let short = json!({"points": [free([0.0; 3]), free([170.0, 0.0, 0.0]), free([170.0, 0.0, 180.0]), free([900.0, 0.0, 180.0])], "size": "DN50", "auto": false, "least": 50});
    assert!(route(&short).unwrap().told().contains("a pipe of only 28 mm"), "{}", route(&short).unwrap().told());
}
