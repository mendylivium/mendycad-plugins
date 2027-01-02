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
    for p in r.pieces.iter().filter(|p| p.tag.ends_with("gasket") || !parts::in_joint(&p.tag)) {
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

/// A valve or a tee from the library, dropped on a pipe of the route.
#[test]
fn what_is_dropped_on_a_pipe_goes_in_it() {
    let dropped = |at: V, inputs: Value| json!({"kind": "free", "point": at, "item": {"id": "x", "inputs": inputs}});
    let mut i = json!({"points": [free([0.0; 3]), free([3000.0, 0.0, 0.0])], "size": "DN50", "auto": false, "valve_type": "Gate valve",
        "valves": [free([500.0, 0.0, 0.0]), dropped([1200.0, 0.0, 0.0], json!({"type": "Ball valve", "size": "DN50 (2 in)"}))],
        "tees": [dropped([2200.0, 0.0, 0.0], json!({"type": "Tee", "size": "DN80 (3 in)"}))]});
    let r = route(&i).unwrap();
    joined(&r);
    let name = |r: &Route, t: &str| r.pieces.iter().find(|p| p.tag == t).unwrap().part.name.clone();
    assert!(name(&r, "valve1").starts_with("Gate") && name(&r, "valve2").starts_with("Ball"), "{} {}", name(&r, "valve1"), name(&r, "valve2"));
    assert_eq!(r.pieces.iter().filter(|p| p.cut.is_some()).count(), 4);
    // The pipe gives the size, and it is said; only where it is another.
    let told: Vec<&String> = r.notes.iter().filter(|n| n.contains("size of the pipe")).collect();
    assert_eq!(told, ["Warning: Tee 1 is made in the size of the pipe, DN50, not in DN80"]);
    // Glued ones do not go in steel, nor these in plastic.
    i["valves"] = json!([dropped([1200.0, 0.0, 0.0], json!({"glued_type": "Ball valve", "standard": "PVC-U, PN16", "glued_size": "d63"}))]);
    assert!(route(&i).err().unwrap().contains("this ball valve is for glued pipe, and the route is steel"));
    (i["standard"], i["glued_size"], i["tees"]) = (json!("PVC-U, PN16"), json!("d63"), json!([]));
    let r = route(&i).unwrap();
    assert!(name(&r, "valve1").contains("d63") && !r.notes.iter().any(|n| n.contains("size of the pipe")), "{} {:?}", name(&r, "valve1"), r.notes);
}

/// A pipe is not longer than its place, wherever a valve was dropped.
#[test]
fn no_pipe_runs_into_a_valve() {
    for x in [900.123456, 947.73777, 1000.9999, 1319.50049] {
        let i = json!({"points": [free([0.0; 3]), free([2600.0, 0.0, 0.0])], "standard": "PVC-U, PN16", "glued_size": "d110", "auto": false, "valves": [free([x, 0.0, 0.0])]});
        let free = 2600.0 - route(&i).unwrap().length();
        let taken = parts::glued::valve_reach(&sized("d110", Standard::Pvc(16)).unwrap()).unwrap();
        let more = free - taken[0] - taken[1];
        assert!((0.0..0.0021).contains(&(more + 1e-9)), "{x}: {more}");
    }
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
    assert!(t.starts_with("\u{feff}Route,Item,Quantity,Cut length (mm),Mass (kg),Reference\r\n") && t.contains("\r\nTotal pipe,,,1848,"), "{t}");
    // In French: its words, decimal comma, and ; between the cells.
    q["language"] = json!("fr-FR");
    answer(&q, &mut |_| Value::Null);
    let t = std::fs::read_to_string(dir.join("Cut List.csv")).unwrap();
    assert!(t.starts_with("\u{feff}Parcours;Article;Quantité;Longueur de coupe (mm);Masse (kg);Référence\r\n") && t.contains("\"Tube DN50 60,3 x 3,6\";2;924;9,3;") && t.contains("\r\nTotal tube;;;1848;9,3;"), "{t}");
    q["language"] = json!("en-US");
    // Issue #89: of two joints, each with one set of bolts, what to buy.
    let was = q["features"][0]["inputs"].clone();
    for (k, v) in [("flanged", json!([free([0.0, 400.0, 0.0]), free([500.0, 1000.0, 0.0])])), ("gasket", json!(3)), ("bolt_rows", json!("One set for each joint")), ("bolt_material", json!("Steel 8.8, zinc plated"))] {
        q["features"][0]["inputs"][k] = v;
    }
    answer(&q, &mut |_| Value::Null);
    let t = std::fs::read_to_string(dir.join("Cut List.csv")).unwrap();
    for row in ["\"Bolts M16 x 65, 8.8 zinc plated\",8,", "\"Nuts M16, 8 zinc plated\",8,", "\"Washers M16, zinc plated\",16,", "\"Gasket DN50 PN16, 3 mm\",2,"] {
        assert!(t.contains(row), "{row} {t}");
    }
    assert!(!t.contains("Bolt set"), "{t}");
    q["features"][0]["inputs"] = was;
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

// ---- glued ----

fn cut(r: &Route) -> Vec<f64> {
    r.pieces.iter().filter_map(|p| p.cut).map(|c| (c.0 * 10.0).round() / 10.0).collect()
}

fn pvc_line(x: f64) -> Value {
    json!({"points": [port([x, 150.0, 0.0], [1.0, 0.0, 0.0], "d63", "pipe"), free([-1700.0, 150.0, 0.0]), free([-1700.0, 150.0, 800.0]), free([-500.0, 150.0, 800.0]), free([-500.0, 900.0, 800.0])],
        "standard": "PVC-U, PN16", "glued_size": "As the port", "auto": false, "least": 50, "valves": [free([-1100.0, 150.0, 800.0])]})
}

/// A line that was worked out by hand (issue 45): each pipe goes from
/// stop to stop.
#[test]
fn a_glued_line_is_cut_as_by_hand() {
    let r = route(&pvc_line(-2200.0)).unwrap();
    assert_eq!(cut(&r), [466.0, 732.0, 506.8, 520.4, 716.0]);
    assert!(r.told().starts_with("2941.2 mm of PVC-U d63 x 4.7, 3 elbows") && !r.told().contains("Warning"), "{}", r.told());
    let count = |n: &str| r.pieces.iter().filter(|p| p.part.name.starts_with(n)).count();
    assert_eq!((count("Elbow PVC-U d63 x 4.7 90°"), count("Union ball valve PVC-U d63"), r.pieces.len()), (3, 1, 9));
    let moved = route(&pvc_line(-2400.0)).unwrap();
    assert_eq!(cut(&moved), [666.0, 732.0, 506.8, 520.4, 716.0]);
    // Of PN10 it is the same line with a thinner wall.
    let mut i = pvc_line(-2200.0);
    i["standard"] = json!("PVC-U, PN10");
    let r = route(&i).unwrap();
    assert!((r.length() - 2941.2).abs() < 0.01 && r.told().contains("d63 x 3,"));
}

/// Every pipe ends at the stop of a fitting, on its axis, and every fitting
/// has a pipe between it and the next.
fn stops_meet(r: &Route) {
    let pipes: Vec<(V, V)> = r.pieces.iter().filter(|p| p.cut.is_some()).map(|p| (p.at, add(p.at, p.u, p.cut.unwrap().0))).collect();
    for p in r.pieces.iter().filter(|p| p.part.name.contains("PVC-U") && p.cut.is_none()) {
        let made = [crate::parts::glued::elbow(&r.pipe, 90.0).unwrap(), crate::parts::glued::elbow(&r.pipe, 45.0).unwrap(), crate::parts::glued::tee(&r.pipe).unwrap(), crate::parts::glued::coupling(&r.pipe).unwrap()];
        let Some(whole) = made.into_iter().find(|m| m.name == p.part.name) else { continue };
        let whole = Placed { part: whole, ..p.clone() };
        for name in whole.part.ports.iter().map(|q| q.name).filter(|n| *n != "branch") {
            let (at, _) = whole.port(name);
            assert!(pipes.iter().any(|(a, b)| dist(*a, at) < 0.01 || dist(*b, at) < 0.01), "{} {name} at {at:?}: {pipes:?}", p.tag);
        }
    }
}

/// Each pipe with a socket has the end of the one before it in that, at the
/// bottom of the socket; and none is longer than what is sold.
fn pipes_go_into_each_other(r: &Route, stock: f64) -> usize {
    let bell = r.pipe.glue().unwrap().socket;
    let pipes: Vec<&Placed> = r.pieces.iter().filter(|p| p.cut.is_some()).collect();
    let mut n = 0;
    for p in &pipes {
        let (l, kg) = p.cut.unwrap();
        if !p.part.name.starts_with("Pipe with socket") {
            assert!(l <= stock - crate::parts::glued::flared(&r.pipe) + 1e-3, "its socket is sawn off: {l}");
            continue;
        }
        n += 1;
        assert!(l <= stock + 1e-3 && kg > crate::parts::mass(&r.pipe, l) * 1.0001);
        let bottom = add(p.at, p.u, bell);
        let before = pipes.iter().filter(|q| dot(q.u, p.u) > 0.999 && dist(add(q.at, q.u, q.cut.unwrap().0), bottom) < 0.01).count();
        assert_eq!(before, 1, "{} at {:?}", p.tag, p.at);
    }
    n
}

/// 28 m of pipe with sockets, as they are sold in 6 m.
#[test]
fn a_long_line_of_pipes_with_sockets() {
    for (size, bell) in [("d63", 61.0), ("d110", 89.0)] {
        let i = json!({"points": [free([0.0; 3]), free([28000.0, 0.0, 0.0])], "standard": "PVC-U, PN10", "glued_size": size, "auto": false, "stock": 6000, "joints": "Socket on the pipe"});
        let r = route(&i).unwrap();
        assert_eq!((r.pipe.glue().unwrap().socket, r.pieces.len(), pipes_go_into_each_other(&r, 6000.0)), (bell, 5, 4));
        // All but the first and the last are one article.
        let names: Vec<&str> = r.pieces.iter().map(|p| p.part.name.as_str()).collect();
        assert!(names[1] == names[2] && names[2] == names[3] && names[1].ends_with(" L6000"), "{names:?}");
        let end = r.pieces.last().unwrap();
        assert!(dist(add(end.at, end.u, end.cut.unwrap().0), [28000.0, 0.0, 0.0]) < 1e-3);
        assert_eq!(end.port("end"), (add(end.at, end.u, end.cut.unwrap().0), [1.0, 0.0, 0.0]));
        // Its line on drawings is all of it.
        let s = end.step("en-US", None);
        assert!((s["args"]["run"][1][0].as_f64().unwrap() - end.cut.unwrap().0).abs() < 0.01 && s["args"]["run"][1][2] == 0.0);
    }
    // A range from before there were sockets has a usual one.
    let mut v: Value = serde_json::from_str(sizes::RANGE).unwrap();
    v["sizes"].as_array_mut().unwrap().iter_mut().for_each(|s| s["socket"] = json!(0));
    assert_eq!(sizes::range(&v.to_string()).unwrap().iter().find(|s| s.dn == "d110").unwrap().glue.unwrap().socket, 89.0);
    // One piece needs no joint; a stock no longer than its socket is refused.
    let one = |stock: f64| route(&json!({"points": [free([0.0; 3]), free([2000.0, 0.0, 0.0])], "standard": "PVC-U, PN10", "glued_size": "d110", "auto": false, "stock": stock, "joints": "Socket on the pipe"}));
    assert_eq!(one(6000.0).unwrap().pieces.len(), 1);
    assert!(one(250.0).err().unwrap().contains("too short"));
}

#[test]
fn glued_pipes_reach_the_stops() {
    let ends = |a: &str, b: &str| json!([port([0.0; 3], UP, a, "flange"), port([1500.0, 700.0, 900.0], [-1.0, 0.0, 0.0], b, "flange")]);
    for (a, b, size) in [("DN50", "DN50", "As the port"), ("DN50", "DN40", "As the port"), ("DN40", "DN50", "d50"), ("DN25", "DN80", "d63")] {
        for solution in [1, 2, 5] {
            let i = json!({"points": ends(a, b), "standard": "PVC-U, PN16", "glued_size": size, "auto": true, "solution": solution, "least": 50, "bolts": true, "stock": 400});
            let r = route(&i).unwrap_or_else(|e| panic!("{a} {b} {size}: {e}"));
            stops_meet(&r);
            assert!(!r.told().contains("Warning"), "{a} {b} {size} {solution}: {}", r.told());
            let count = |n: &str| r.pieces.iter().filter(|p| p.part.name.starts_with(n)).count();
            assert_eq!((count("Flange adapter"), count("Bolt set")), (2, 2));
            assert!(count("Coupling") > 0 && cut(&r).iter().all(|c| *c >= 44.0 && *c <= 400.0), "{:?}", cut(&r));
            // The same with sockets on the pipes: no couplings, and as long.
            let mut j = i.clone();
            j["joints"] = json!("Socket on the pipe");
            let s = route(&j).unwrap_or_else(|e| panic!("{a} {b} {size}: {e}"));
            stops_meet(&s);
            pipes_go_into_each_other(&s, 400.0);
            assert!(!s.told().contains("Warning") && s.pieces.iter().all(|p| !p.part.name.starts_with("Coupling")), "{a} {b} {size} {solution}: {}", s.told());
        }
    }
    // Nothing is made of what is not sold.
    let mut i = pvc_line(-2200.0);
    i["points"][4] = json!(free([-300.0, 900.0, 800.0]));
    assert!(route(&i).err().unwrap().contains("Glued elbows are made in 45° and 90° only"));
    let small = json!({"points": [port([0.0; 3], UP, "d25", "pipe"), free([0.0, 900.0, 0.0])], "standard": "PVC-U, PN10"});
    assert!(route(&small).err().unwrap().contains("\"d25\""));
    let steel = json!({"points": [port([0.0; 3], UP, "d63", "pipe"), free([0.0, 900.0, 0.0])]});
    assert!(route(&steel).err().unwrap().contains("choose the Standard PVC-U"));
}

/// 45° elbows, a tee and a valve too near to them: moved as far as the
/// sockets need.
#[test]
fn sockets_do_not_run_into_each_other() {
    let i = json!({"points": [free([0.0; 3]), free([800.0, 0.0, 0.0]), free([1300.0, 0.0, 500.0]), free([2000.0, 0.0, 500.0])], "standard": "PVC-U, PN16", "glued_size": "d110", "auto": false,
        "least": 0, "tees": [free([700.0, 0.0, 0.0])], "valves": [free([1400.0, 0.0, 500.0])]});
    let r = route(&i).unwrap();
    stops_meet(&r);
    assert!(cut(&r).iter().all(|c| *c > 123.9) && !r.told().contains("Warning"), "{:?} {}", cut(&r), r.told());
}

#[test]
fn glued_fittings_on_ports() {
    let on = |kind: &str, size: &str, what: &str| {
        let i = json!({"at": [port([0.0; 3], UP, size, kind)], "standard": "PVC-U, PN16", "glued_type": what, "glued_size": "d63"});
        fitting(&i).unwrap_or_else(|e| panic!("{what} on {kind}: {e}")).0
    };
    for what in ["Elbow 90°", "Elbow 45°", "Tee", "Ball valve", "Reducer", "Coupling", "Cap", "Flange adapter"] {
        assert_eq!(on("pipe", "d63", what).len(), 1, "{what}");
        let p = on("socket", "d63", what);
        assert_eq!(p.len(), if what == "Reducer" { 1 } else { 2 }, "{what}");
        let p = on("flange", "DN50", what);
        assert!(p.iter().any(|q| q.part.name == "Flange adapter PVC-U d63 DN50 PN16"), "{what}");
    }
    assert!(fitting(&json!({"at": [port([0.0; 3], UP, "d140", "pipe")], "standard": "PVC-U, PN16", "glued_type": "Ball valve"})).err().unwrap().contains("no ball valve for d140"));
}

/// The file of the range is told what is wrong with it.
#[test]
fn a_range_is_checked() {
    let good = include_str!("../ranges/pvc-u.json");
    let all = crate::sizes::range(good).unwrap();
    assert_eq!((all.len(), all[6].dn, all[6].iso), (13, "d63", (63.0, 4.7)));
    assert!(crate::sizes::range(&good.replace("[34, 72, 75.5]", "[34, 30, 75.5]")).err().unwrap().contains("d63"));
    assert!(crate::sizes::range(&good.replacen("\"outside\": 16", "\"outside\": \"16\"", 1)).err().unwrap().contains("outside of d16"));
}

// ---- a click on a part ----

/// A pump with two ports at x = 0 and a tank with three at x = 3000.
fn room(features: Value) -> Value {
    let port = |name: &str, at: V, out: V| json!({"name": name, "point": at, "direction": out, "size": "DN50", "kind": "flange", "depth": 0});
    json!({"command": "route", "features": features, "model": {"components": [
        {"id": 1, "name": "Pump<1>", "boxes": [[[-200, 0, -100], [100, 300, 100]]], "ports": [port("discharge", [0.0, 300.0, 0.0], UP), port("suction", [100.0, 150.0, 0.0], [1.0, 0.0, 0.0])]},
        {"id": 2, "name": "Tank<1>", "boxes": [[[3000, 0, -400], [3800, 1500, 400]]], "ports": [port("top", [3400.0, 1500.0, 0.0], UP), port("low", [3000.0, 150.0, 0.0], [-1.0, 0.0, 0.0]), port("back", [3800.0, 150.0, 0.0], [1.0, 0.0, 0.0])]}]}})
}

fn on(id: u64, at: V, kind: &str) -> Value {
    json!({"kind": kind, "point": at, "direction": UP, "on": {"id": id, "point": at}})
}

#[test]
fn a_click_on_a_part_takes_its_best_port() {
    let mut no = |_: Value| Value::Null;
    let mut r = room(json!([]));
    // The middle of the pump's back and of the tank's lid: neither is near
    // the two ports that face each other.
    r["inputs"] = json!({"points": [on(1, [-200.0, 280.0, 0.0], "face"), on(2, [3400.0, 1500.0, 100.0], "face")], "auto": true, "solution": 1, "least": 50});
    let a = answer(&r, &mut no);
    let said = a["message"].as_str().unwrap_or_else(|| panic!("{a}")).to_string();
    assert!(said.contains("0 elbows") && said.contains("port suction of Pump<1>") && said.contains("port low of Tank<1>"), "{said}");
    let data = a["edit"]["data"].clone();
    // Made again, it stays there, also when another would be shorter now.
    let mut again = r.clone();
    again["feature"] = json!({"id": 9});
    again["data"] = data.clone();
    again["model"]["components"][1]["ports"][1]["point"] = json!([3000, 150, 2500]);
    let b = answer(&again, &mut no);
    assert_eq!(b["edit"]["data"]["ends"], data["ends"], "{b}");
    assert!(!b["message"].as_str().unwrap().contains("The end is on"));
    // The next route does not take the ports this one has.
    let first = json!([{"id": 9, "name": "Route1", "command": "route", "inputs": r["inputs"], "data": data}]);
    let mut second = room(first);
    second["inputs"] = r["inputs"].clone();
    let c = answer(&second, &mut no);
    let said = c["message"].as_str().unwrap_or_else(|| panic!("{c}"));
    assert!(said.contains("port discharge of Pump<1>") && !said.contains("port low"), "{said}");
    // The list has the route as it is.
    second["command"] = json!("list");
    let list = answer(&second, &mut no).to_string();
    assert!(list.contains("Weld neck flange") && list.contains("Total"), "{list}");
    // The rim of a nozzle, a port and a point in the open stay what they are.
    for p in [on(1, [0.0, 0.0, 0.0], "center"), port([0.0, 300.0, 0.0], UP, "DN50", "flange"), free([0.0, 900.0, 0.0])] {
        let i = json!({"points": [p, free([900.0, 900.0, 0.0])]});
        let t = crate::free::take(&r, &i, None, &Value::Null, "points", &Around::default());
        assert!(t.inputs == i && t.kept.is_null() && t.notes.is_empty());
    }
    // A fitting goes to the nearest free one.
    let mut f = room(json!([]));
    f["command"] = json!("fitting");
    f["inputs"] = json!({"at": [on(2, [3500.0, 1500.0, 0.0], "face")], "type": "Gate valve"});
    let d = answer(&f, &mut no);
    assert!(d["message"].as_str().unwrap_or_else(|| panic!("{d}")).contains("port top of Tank<1>"), "{d}");
    // Both ends on one part: two ports of it.
    let mut b = room(json!([]));
    b["inputs"] = json!({"points": [on(2, [3400.0, 1500.0, 100.0], "face"), on(2, [3000.0, 700.0, 100.0], "face")], "auto": true});
    let e = answer(&b, &mut no);
    assert!(e["edit"]["data"]["ends"][0]["port"] != e["edit"]["data"]["ends"][1]["port"], "{e}");
}

#[test]
fn each_tee_has_its_angle() {
    let mut i = json!({"points": [free([0.0; 3]), free([6000.0, 0.0, 0.0])], "size": "DN50", "auto": false, "tees": [free([1000.0, 0.0, 0.0]), free([3000.0, 0.0, 0.0]), free([5000.0, 0.0, 0.0])], "branch_turn": 90.0, "branch_turns": "0, , -90"});
    let out = |i: &Value| -> Vec<V> {
        let r = route(i).unwrap();
        (1..=3).map(|n| r.pieces.iter().find(|p| p.tag == format!("tee{n}")).unwrap().port("branch").1.map(|x| x.round() + 0.0)).collect()
    };
    assert_eq!(out(&i), [UP, [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]]);
    i["branch_turns"] = json!("");
    assert_eq!(out(&i), [[0.0, 0.0, 1.0]; 3]);
    i["branch_turns"] = json!("1, 2, 3, 4");
    assert!(route(&i).err().unwrap().contains("4 angles for 3"));
    i["branch_turns"] = json!("up");
    assert!(route(&i).is_err());
}

#[test]
fn saddles_leave_the_pipe_whole() {
    for (std, key, size, branch) in [("ISO", "size", "DN50", "DN25"), ("PVC-U, PN16", "glued_size", "d63", "d32")] {
        let mut i = json!({"points": [free([0.0; 3]), free([6000.0, 0.0, 0.0])], "standard": std, "auto": false, "saddles": [free([1000.0, 30.0, 0.0]), free([1000.0, 30.0, 0.0]), free([3.0, 0.0, 0.0])], "saddle_turns": "0, 90"});
        i[key] = json!(size);
        let r = route(&i).unwrap();
        assert_eq!(r.pieces.iter().filter(|p| p.cut.is_some()).count(), 1, "{std}: one pipe");
        let at: Vec<&Placed> = r.pieces.iter().filter(|p| p.tag.starts_with("saddle")).collect();
        let w = at[0].part.length;
        assert!(at[0].part.name.ends_with(&format!("x {branch}")), "{}", at[0].part.name);
        // Where it was put; the next beside it; the last off the end.
        assert!((at[0].at[0] - (1000.0 - w / 2.0)).abs() < 1e-6 && ((at[1].at[0] - at[0].at[0]).abs() - w).abs() < 1e-6 && at[2].at[0] >= 0.0, "{std}");
        assert!(dist(at[0].port("branch").1, UP) < 1e-9 && dist(at[1].port("branch").1, [0.0, 0.0, 1.0]) < 1e-9);
        // The next route starts there.
        assert_eq!(at[0].part.ports[0].kind, if std == "ISO" { "pipe" } else { "socket" });
        i[if std == "ISO" { "saddle_size" } else { "glued_saddle" }] = json!(size);
        assert!(route(&i).err().unwrap().contains("smaller one, or a tee"));
    }
}

#[test]
fn a_route_has_its_color() {
    let mut i = json!({"points": [free([0.0; 3]), free([0.0, 1000.0, 0.0]), free([900.0, 1000.0, 0.0])], "size": "DN50", "auto": false, "color": "#ff0000", "valves": [free([400.0, 1000.0, 0.0])]});
    let red = |i: &Value| -> Vec<String> { route(i).unwrap().pieces.iter().filter(|p| p.step("en-US", None)["args"]["color"] == json!([1.0, 0.0, 0.0])).map(|p| p.tag.clone()).collect() };
    assert!(red(&i).is_empty());
    let articles = |i: &Value| -> Vec<Value> { route(i).unwrap().pieces.iter().map(|p| json!([p.part.name, p.part.steps])).collect() };
    let plain = articles(&i);
    i["paint"] = json!(true);
    let r = red(&i);
    assert!(r.iter().any(|t| t == "elbow1") && r.iter().filter(|t| t.starts_with("pipe")).count() == 3 && !r.iter().any(|t| t.starts_with("valve")), "{r:?}");
    // The parts are the same ones in every color: one article each.
    assert_eq!(articles(&i), plain);
}

/// The pipes that do not stand fall by the slope.
fn all_fall(r: &Route, slope: f64) {
    let mut lying = 0;
    for p in r.pieces.iter().filter(|p| p.cut.is_some()) {
        let run = p.u[0].hypot(p.u[2]);
        if run > 0.1 {
            assert!((-p.u[1] / run - slope).abs() < 1e-3 * slope.abs(), "{}: {:?}", p.tag, p.u);
            lying += 1;
        }
    }
    assert!(lying > 0);
}

#[test]
fn drains_fall() {
    let drain = |points: Value, auto: bool, slope: f64| route(&json!({"points": points, "standard": "PVC-U, PN10", "glued_size": "d110", "auto": auto, "slope": slope}));
    let down = || json!([free([0.0, 1200.0, 0.0]), free([0.0; 3]), free([5000.0, 0.0, 0.0]), free([5000.0, 0.0, 4000.0])]);
    for slope in [0.5, 1.0, 3.0, -1.0] {
        let r = drain(down(), false, slope).unwrap();
        all_fall(&r, slope / 100.0);
        assert!(!r.told().contains("Warning"), "{}", r.told());
        let end = &r.data["path"][3][1];
        assert!((end.as_f64().unwrap() + 90.0 * slope).abs() < 1e-6, "{end}");
        assert_eq!(r.pieces.iter().filter(|p| p.part.name.starts_with("Elbow") && p.part.name.contains("90°")).count(), 2);
    }
    // Level as before, to the last digit.
    let plain = |i: Value| route(&i).unwrap().data["path"].clone();
    let i = json!({"points": down(), "standard": "PVC-U, PN10", "glued_size": "d110", "auto": false});
    assert_eq!(plain(i), drain(down(), false, 0.0).unwrap().data["path"]);
    // Between two ports: with the second as low as the pipe comes out there
    // is one elbow; lower, the way has a drop. Both ports are met.
    let ports = |y: f64| json!([port([0.0; 3], [1.0, 0.0, 0.0], "d110", "pipe"), port([8000.0, y, 6000.0], [0.0, 0.0, -1.0], "d110", "pipe")]);
    for (y, elbows) in [(-140.0, 1), (-1140.0, 2)] {
        let r = drain(ports(y), true, 1.0).unwrap();
        all_fall(&r, 0.01);
        let path = r.data["path"].as_array().unwrap();
        assert!((path[path.len() - 1][1].as_f64().unwrap() - y).abs() < 1e-6);
        assert_eq!(r.pieces.iter().filter(|p| p.tag.starts_with("elbow")).count(), elbows, "{y}");
    }
    // One that is too high, and nothing upright: how much is told.
    let e = drain(json!([free([0.0; 3]), port([10000.0, 0.0, 0.0], [-1.0, 0.0, 0.0], "d110", "pipe")]), false, 1.0).err().unwrap();
    assert!(e.contains("100 mm lower"), "{e}");
}

#[test]
fn a_flange_lies_flat_on_its_port() {
    let ends = json!([port([0.0, 3000.0, 0.0], [1.0, 0.0, 0.0], "DN100", "flange"), port([7000.0, 1000.0, 4000.0], [1.0, 0.0, 0.0], "DN100", "flange")]);
    let r = route(&json!({"points": ends, "standard": "PVC-U, PN10", "glued_size": "d110", "auto": true, "slope": 1.5})).unwrap();
    all_fall(&r, 0.015);
    let at_ends: Vec<&Placed> = r.pieces.iter().filter(|p| p.tag.starts_with("start") || p.tag.starts_with("end")).collect();
    assert!(at_ends.len() >= 2 && at_ends.iter().all(|p| p.u[0].abs() > 1.0 - 1e-12));
}

#[test]
fn joints_make_room_for_clamps() {
    let sites: Vec<f64> = (0..20).map(|n| 500.0 + 1375.0 * n as f64).collect();
    for (branch, socket) in [("d32", false), ("Automatic", false), ("d32", true)] {
        let mut i = json!({"points": [free([0.0; 3]), free([28000.0, 0.0, 0.0])], "standard": "PVC-U, PN10", "glued_size": "d63", "auto": false, "stock": 6000,
            "saddles": sites.iter().map(|x| free([*x, 0.0, 0.0])).collect::<Vec<_>>(), "glued_saddle": branch});
        if socket {
            i["joints"] = json!("Socket on the pipe");
        }
        let r = route(&i).unwrap();
        stops_meet(&r);
        let along = |tag: &str| -> Vec<(f64, f64)> { r.pieces.iter().filter(|p| p.tag.starts_with(tag)).map(|p| (p.at[0], p.at[0] + p.part.length)).collect() };
        let (clamps, mut joints) = (along("saddle"), along("coupling"));
        if socket {
            assert!(joints.is_empty() && pipes_go_into_each_other(&r, 6000.0) > 0);
            let long = crate::parts::glued::flared(&r.pipe);
            joints = r.pieces.iter().filter(|p| p.part.name.starts_with("Pipe with socket")).map(|p| (p.at[0], p.at[0] + long)).collect();
        }
        assert!(clamps.len() == 20 && joints.len() >= 4);
        for (c, x) in clamps.iter().zip(&sites) {
            assert!(((c.0 + c.1) / 2.0 - x).abs() < 1e-6, "moved from {x} to {c:?}");
            assert!(joints.iter().all(|j| c.1 <= j.0 + 1e-6 || c.0 >= j.1 - 1e-6), "{c:?} on {joints:?}");
        }
        assert!(cut(&r).iter().all(|l| *l <= 6000.0));
    }
    // A branch that is not in the range.
    let one = |size: &str| route(&json!({"points": [free([0.0; 3]), free([3000.0, 0.0, 0.0])], "standard": "PVC-U, PN10", "glued_size": "d63", "auto": false, "saddles": [free([900.0, 0.0, 0.0])], "glued_saddle": size}));
    assert!(one("d25").err().unwrap().contains("no d25") && one("d32").is_ok());
}

#[test]
fn an_article_has_one_code() {
    let v: Value = serde_json::from_str(sizes::RANGE).unwrap();
    assert!(!sizes::coded(&sizes::range(sizes::RANGE).unwrap()));
    let with = |change: &dyn Fn(&mut Value)| {
        let mut v = v.clone();
        change(&mut v["ref"]);
        sizes::range(&v.to_string()).unwrap()
    };
    let list = with(&|r| {
        r["d63"]["pipe"]["PN10"] = json!("A-1");
        r["d63"]["elbow90"] = json!(4711);
        r["d63"]["saddle"]["d32"] = json!(" S-32 ");
    });
    assert!(sizes::coded(&list) && sizes::doubled(&list).is_empty());
    let size: &'static sizes::Size = Box::leak(Box::new(list)).iter().find(|s| s.dn == "d63").unwrap();
    let [a, b] = [10, 16].map(|pn| Pipe { size, standard: Standard::Pvc(pn) });
    assert_eq!((a.code("pipe", ""), b.code("pipe", ""), a.code("elbow90", ""), b.code("elbow90", "")), (Some("A-1"), Some(""), Some("4711"), Some("4711")));
    assert_eq!((a.code("saddle", "d32"), a.code("reducer", "d50"), a.code("nothing", "")), (Some("S-32"), Some(""), Some("")));
    assert_eq!(sized("DN50", Standard::Iso).unwrap().code("pipe", ""), None);
    let twice = with(&|r| (r["d63"]["tee"], r["d50"]["tee"]) = (json!("T"), json!("T")));
    assert_eq!(sizes::doubled(&twice), ["T is the reference of d50 tee and of d63 tee"]);
    // As it is told to Mendy.
    let mut p = Placed::new("elbow1", parts::glued::elbow(&a, 90.0).unwrap(), [0.0; 3], UP, [1.0, 0.0, 0.0]);
    let s = p.step("fr-FR", None);
    assert_eq!((&s["args"]["properties"]["PartNo"], &s["args"]["properties"]["Description"]), (&json!("4711"), &json!("Coude PVC-U d63 x 3 90°")));
    assert!(s["args"]["group"].is_null());
    p.part.code = None;
    assert!(p.step("en-US", Some("Drain"))["args"]["properties"].is_null());
}

#[test]
fn pipes_run_with_the_flow_and_belong_to_a_network() {
    let request = |i: Value, data: Value| json!({"command": "route", "inputs": i, "data": data, "language": "pt-BR", "feature": {"id": 1}});
    let mut i = json!({"points": [free([0.0; 3]), free([3000.0, 0.0, 0.0]), free([3000.0, 0.0, 2000.0])], "standard": "PVC-U, PN10", "glued_size": "d110", "auto": false, "slope": 1.0, "network": "Drain"});
    let said = answer(&request(i.clone(), Value::Null), &mut |_| Value::Null);
    let steps = said["edit"]["steps"].as_array().unwrap();
    assert!(steps.iter().all(|s| s["args"]["group"] == "Drain"), "{said}");
    let pipe = steps.iter().map(|s| &s["args"]).find(|a| a["tag"] == "pipe1").unwrap();
    assert!(pipe["name"].as_str().unwrap().starts_with("Tubo PVC-U d110"));
    assert_eq!(pipe["properties"]["Size"], "d110 PN10");
    let l: f64 = pipe["properties"]["Length"].as_str().unwrap().parse().unwrap();
    assert!((pipe["run"][1][2].as_f64().unwrap() - l).abs() < 0.1 && l > 2900.0);
    // Down the drain: its Z is the way it flows.
    assert!(pipe["z_axis"][0].as_f64().unwrap() > 0.99 && pipe["z_axis"][1].as_f64().unwrap() < -0.009);
    // Taken out again, and never touched if it was never said.
    i["network"] = json!("");
    let group = |data: Value| answer(&request(i.clone(), data), &mut |_| Value::Null)["edit"]["steps"][0]["args"]["group"].clone();
    assert_eq!((group(said["edit"]["data"].clone()), group(Value::Null)), (json!(""), Value::Null));
}

/// Two flanges stand apart by their gasket, and the pipe is cut for it.
#[test]
fn a_gasket_between_the_flanges() {
    let mut i = json!({"points": [port([0.0; 3], [1.0, 0.0, 0.0], "DN50", "flange"), port([1000.0, 0.0, 0.0], [-1.0, 0.0, 0.0], "DN50", "flange")], "size": "As the port", "auto": false});
    let none = route(&i).unwrap().length();
    i["gasket"] = json!(3);
    i["valves"] = json!([free([500.0, 0.0, 0.0])]);
    let with = route(&i).unwrap();
    joined(&with);
    i["valves"] = json!([]);
    let r = route(&i).unwrap();
    joined(&r);
    assert!((none - r.length() - 6.0).abs() < 1e-3, "{none} {}", r.length());
    let named = |r: &Route, t: &str| r.pieces.iter().find(|p| p.tag == t).unwrap_or_else(|| panic!("{t}")).part.name.clone();
    assert_eq!(named(&r, "startgasket"), "Gasket DN50 PN16, 3 mm");
    // 18 + 3 + 18 with washers, nut and thread: 63.7.
    assert_eq!(named(&r, "startbolts"), "Bolt set M16 x 65, 4 pcs");
    assert_eq!(with.pieces.iter().filter(|p| p.tag.ends_with("gasket")).count(), 4);
    assert!((r.length() - with.length() - 2.0 * (45.0 + 3.0) - 150.0).abs() < 1e-3);
    // Each article in a row of its own.
    i["bolt_rows"] = json!("Bolts, nuts and washers");
    let r = route(&i).unwrap();
    assert_eq!(["startbolts", "startnuts", "startwashers"].map(|t| named(&r, t)), ["Bolts M16 x 65, 4 pcs", "Nuts M16, 4 pcs", "Washers M16, 8 pcs"]);
    // A port that says how thick its flange is.
    i["points"][0]["port"]["depth"] = json!(40.0);
    let r = route(&i).unwrap();
    assert_eq!((named(&r, "startbolts"), named(&r, "endbolts")), ("Bolts M16 x 90, 4 pcs".into(), "Bolts M16 x 65, 4 pcs".into()));
    joined(&r);
}

const JOINT: Joint = Joint { gasket: 3.0, bolts: true, apart: false, size: None, long: None, grade: None };

/// Their material, size and length may be chosen, and have to fit.
#[test]
fn bolts_may_be_chosen() {
    let mut i = json!({"points": [free([0.0; 3]), free([2000.0, 0.0, 0.0])], "size": "DN50", "auto": false, "gasket": 3, "flanged": [free([1000.0, 0.0, 0.0])], "bolt_size": "Automatic", "bolt_length": "Automatic", "bolt_material": "Not given"});
    let names = |i: &Value| -> Vec<String> { route(i).unwrap().pieces.iter().filter(|p| ["bolts", "nuts", "washers"].iter().any(|t| p.tag.ends_with(t))).map(|p| p.part.name.clone()).collect() };
    assert_eq!(names(&i), ["Bolt set M16 x 65, 4 pcs"]);
    i["bolt_material"] = json!("Stainless steel A2-70");
    i["bolt_length"] = json!("80 mm");
    assert_eq!(names(&i), ["Bolt set M16 x 80, 4 pcs, A2-70"]);
    i["bolt_size"] = json!("M12");
    i["bolt_rows"] = json!("Bolts, nuts and washers");
    i["bolt_material"] = json!("Steel 8.8, zinc plated");
    assert_eq!(names(&i), ["Bolts M12 x 80, 4 pcs, 8.8 zinc plated", "Nuts M12, 4 pcs, 8 zinc plated", "Washers M12, 8 pcs, zinc plated"]);
    assert_eq!(parts::pieces("Nuts M12, 4 pcs, 8 zinc plated"), Some(("Nuts M12, 8 zinc plated".into(), 4)));
    assert_eq!(parts::pieces("Gasket DN50 PN16, 3 mm"), None);
    let wrong = |i: &Value| route(i).err().unwrap();
    i["bolt_length"] = json!("55 mm");
    assert_eq!(wrong(&i), "Flanged joint 1: M12 bolts of 55 mm are too short: flanges of 18 and 18 mm, a gasket of 3 mm, washers and nut need at least 60 mm.");
    i["bolt_length"] = json!("60 mm");
    names(&i);
    i["bolt_size"] = json!("M20");
    assert_eq!(wrong(&i), "Flanged joint 1: M20 bolts do not go through the holes of a DN50 PN16 flange, which are 18 mm. M16 is the largest that does.");
    (i["size"], i["bolt_size"]) = (json!("DN200"), json!("M10"));
    assert!(wrong(&i).contains("too thin"), "{}", wrong(&i));
    // Bolts in inches have their own lengths; metric ones fit there too.
    i = json!({"points": [free([0.0; 3]), free([2000.0, 0.0, 0.0])], "size": "NPS 2", "standard": "ASME Sch 40", "auto": false, "gasket": 3, "flanged": [free([1000.0, 0.0, 0.0])], "bolt_length": "3 1/4 in"});
    assert_eq!(names(&i), ["Bolt set 5/8 in x 3 1/4 in, 4 pcs"]);
    i["bolt_length"] = json!("80 mm");
    assert!(wrong(&i).contains("made in inches") && wrong(&i).contains("at least 2 3/4 in long"), "{}", wrong(&i));
    i["bolt_size"] = json!("M16");
    assert_eq!(names(&i), ["Bolt set M16 x 80, 4 pcs"]);
    i["bolt_length"] = json!("3 in");
    assert!(wrong(&i).contains("made in millimetres") && wrong(&i).contains("at least 70 mm long"), "{}", wrong(&i));
    // A fitting on a flange port: the same.
    let port = json!({"kind": "port", "point": [0.0, 0.0, 0.0], "direction": [0.0, 1.0, 0.0], "port": {"name": "a", "kind": "flange", "size": "DN50"}});
    let f = json!({"type": "Gate valve", "at": [port], "gasket": 3, "bolt_length": "40 mm", "bolt_material": "Stainless steel A4-70"});
    assert!(fitting(&f).err().unwrap().starts_with("M16 bolts of 40 mm are too short"));
    // Every choice of the command is known.
    let m: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
    for c in m["commands"].as_array().unwrap() {
        for input in c["inputs"].as_array().into_iter().flatten() {
            let options = input["options"].as_array().into_iter().flatten().filter_map(Value::as_str).skip(1);
            match input["id"].as_str().unwrap_or_default() {
                "bolt_length" => {
                    for o in options {
                        let l = parts::Long::read(o).unwrap_or_else(|| panic!("{o}"));
                        let (size, standard) = (SIZES.iter().find(|s| s.dn == "DN15").unwrap(), if matches!(l, parts::Long::Mm(_)) { Standard::Iso } else { Standard::Asme(40) });
                        let p = Pipe { size, standard };
                        let made = parts::bolts(&p, [Some(8.0); 2], &Joint { gasket: 0.0, long: Some(l), ..JOINT }).unwrap();
                        assert!(made[0].1.name.contains(&format!(" x {}, ", o.trim_end_matches(" mm"))), "{o}: {}", made[0].1.name);
                    }
                }
                "bolt_material" => options.for_each(|o| assert!(parts::Grade::read(o).is_some(), "{o}")),
                _ => {}
            }
        }
    }
}

#[test]
fn bolts_are_as_long_as_they_are_sold() {
    for (standard, sizes) in [(Standard::Iso, SIZES), (Standard::Asme(40), SIZES)] {
        for size in sizes {
            let p = Pipe { size, standard };
            for gap in [0.0, 1.5, 3.0, 10.0, 50.0] {
                let set = parts::bolts(&p, [None, Some(90.0)], &Joint { gasket: gap, ..JOINT }).unwrap().remove(0).1;
                let long = set.steps[1]["args"]["depth"].as_f64().unwrap();
                let need = p.flange().t + 90.0 + gap;
                assert!(long > need + 15.0 && long < need + 75.0, "{}: {long} for {need}", set.name);
                let l = set.name.split(" x ").nth(1).unwrap().split(',').next().unwrap();
                if standard == Standard::Iso {
                    assert!(l.parse::<u32>().is_ok_and(|l| l % 10 == 0 || l < 70), "{l}");
                } else {
                    assert!(l.ends_with(" in"), "{l}");
                }
            }
        }
    }
    let p = Pipe::of("NPS 2", Standard::Asme(40)).unwrap();
    assert_eq!(parts::bolts(&p, [None; 2], &JOINT).unwrap()[0].1.name, "Bolt set 5/8 in x 2 3/4 in, 4 pcs");
}

/// A joint in the middle of a pipe, of steel and of plastic.
#[test]
fn a_joint_where_the_pipe_comes_apart() {
    let dropped = |at: V, inputs: Value| json!({"kind": "free", "point": at, "item": {"id": "x", "inputs": inputs}});
    let mut i = json!({"points": [free([0.0; 3]), free([2000.0, 0.0, 0.0])], "size": "DN50", "auto": false, "gasket": 3, "gap": 2, "flanged": [free([700.0, 0.0, 0.0]), dropped([1400.0, 0.0, 0.0], json!({"type": "Slip-on flange", "size": "DN50 (2 in)"}))]});
    let r = route(&i).unwrap();
    let has = |r: &Route, t: &str| r.pieces.iter().find(|p| p.tag == t).unwrap_or_else(|| panic!("{t}")).clone();
    for t in ["joint1in", "joint1out", "joint1gasket", "joint1bolts", "joint2in"] {
        has(&r, t);
    }
    assert!(has(&r, "joint1in").part.name.starts_with("Weld neck") && has(&r, "joint2out").part.name.starts_with("Slip-on"));
    // Welds leave their gap; in a slip-on flange the pipe just ends.
    assert_eq!(r.pieces.iter().filter(|p| p.cut.is_some()).count(), 3);
    let set = parts::set_back(&r.pipe);
    assert!((r.length() - (2000.0 - 2.0 * 45.0 - 2.0 * set - 6.0 - 4.0)).abs() < 1e-3, "{}", r.length());
    i["gap"] = json!(0);
    joined(&route(&i).unwrap());
    i = json!({"points": [free([0.0; 3]), free([2000.0, 0.0, 0.0])], "standard": "PVC-U, PN16", "glued_size": "d63", "auto": false, "gasket": 3,
        "flanged": [dropped([1000.0, 0.0, 0.0], json!({"glued_type": "Flange adapter", "standard": "PVC-U, PN16", "glued_size": "d63"}))]});
    joined(&route(&i).unwrap());
    i["saddles"] = json!([free([1060.0, 0.0, 0.0])]);
    let r = route(&i).unwrap();
    assert_eq!(has(&r, "joint1gasket").part.name, "Gasket DN50 PN16, 3 mm");
    assert_eq!(has(&r, "joint1bolts").part.name, "Bolt set M16 x 90, 4 pcs");
    // The gasket is in the middle, and the clamp beside the bolts.
    assert!((has(&r, "joint1gasket").at[0] - 998.5).abs() < 1e-9);
    assert!(has(&r, "saddle1").at[0] > 1000.0 + 1.5 + parts::glued::clamped(&r.pipe));
    // No clamp of steel in it.
    i["flanged"] = json!([dropped([1000.0, 0.0, 0.0], json!({"type": "Slip-on flange", "size": "DN50 (2 in)"}))]);
    assert!(route(&i).err().unwrap().contains("Flanged joint 1"));
}

/// A socket given by its mouth and how deep it is, as by a Connection Point:
/// what goes into it ends at the stop, as where the port is at the stop.
#[test]
fn a_socket_by_its_mouth() {
    let at = |x: f64, depth: f64| {
        let mut p = port([x, 0.0, 0.0], [1.0, 0.0, 0.0], "d63", "socket");
        p["port"]["depth"] = json!(depth);
        p
    };
    let coupling = |p: Value| fitting(&json!({"at": [p], "glued_type": "Coupling", "standard": "PVC-U, PN16"})).unwrap().0.iter().map(|p| p.at[0]).collect::<Vec<_>>();
    assert_eq!(coupling(at(0.0, 0.0)), coupling(at(38.0, 38.0)));
    let line = |p: Value| route(&json!({"points": [p, free([1000.0, 0.0, 0.0])], "standard": "PVC-U, PN16", "glued_size": "As the port", "auto": false})).unwrap().length();
    assert!((line(at(0.0, 0.0)) - line(at(38.0, 38.0))).abs() < 1e-6);
    // A pipe thread has the size of its pipe.
    assert_eq!(sized("G 1 1/2", Standard::Iso).unwrap().size.dn, "DN40");
    assert!(sized("G 9", Standard::Iso).is_none());
}

/// Fittings on a flange, with their gasket.
#[test]
fn fittings_behind_a_gasket() {
    for kind in ["Weld neck flange", "Slip-on flange", "Blind flange", "Gate valve", "Tee", "Elbow 90°", "Cap"] {
        let at = |gasket: f64| {
            let i = json!({"at": [port([0.0; 3], [1.0, 0.0, 0.0], "DN50", "flange")], "type": kind, "gasket": gasket});
            let p = fitting(&i).unwrap().0;
            (p.iter().find(|p| p.tag == "body").unwrap().at[0], p.iter().filter(|p| p.tag.ends_with("gasket")).count())
        };
        let (a, b) = (at(0.0), at(3.0));
        assert_eq!((b.0 - a.0, a.1, b.1), (3.0, 0, if kind == "Gate valve" { 2 } else { 1 }), "{kind}");
    }
    let i = json!({"at": [port([0.0; 3], [1.0, 0.0, 0.0], "DN50", "flange")], "glued_type": "Flange adapter", "standard": "PVC-U, PN16", "gasket": 3});
    let p = fitting(&i).unwrap().0;
    assert_eq!(p.iter().find(|p| p.tag == "body").unwrap().at[0], 3.0);
}
