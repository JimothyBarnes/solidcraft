use std::f64::consts::FRAC_1_SQRT_2;

use serde_json::{Value, json};

use super::*;

fn run(s: &mut Session, id: &str, params: Value) -> Value {
    s.execute(id, &params).unwrap_or_else(|e| panic!("{id} {params}: {e}"))
}

fn refused(s: &mut Session, id: &str, params: Value) -> String {
    match s.execute(id, &params) {
        Ok(v) => panic!("{id} {params} was accepted: {v}"),
        Err(e) => e.to_string(),
    }
}

/// A plate 60 x 40 x 20 from the model's origin, with a hole of 10 through it at X 15, Y 15.
fn plate() -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0], "body_name": "Plate", "name": "Block"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 10, "height": 40, "base": [15, 15, -10], "operation": "cut", "name": "Hole"}));
    s
}

/// The `wcs` of a setup whose origin is selected on `on`.
fn selected(mut on: Value) -> Value {
    on["kind"] = json!("select");
    json!({"origin": on, "orientation": {"kind": "model"}})
}

/// Makes a setup with its origin selected on `on`.
fn setup(s: &mut Session, on: Value) -> String {
    run(s, "cam.setup.create", json!({"wcs": selected(on)}))["id"].as_str().unwrap().to_string()
}

/// Where the setup's zero is, in model coordinates.
fn zero(s: &mut Session, id: &str) -> [f64; 3] {
    let measured = run(s, "cam.setup.measure", json!({"id": id}));
    let at = serde_json::from_value::<[f64; 3]>(measured["placement"]["origin"].clone()).unwrap();
    assert_eq!(measured.get("notes"), None, "{measured}");
    at
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
}

#[test]
fn an_origin_selected_on_the_model_follows_it() {
    let mut s = plate();
    let corner = setup(&mut s, json!({"corner": [60, 40, 20]}));
    let center = setup(&mut s, json!({"edge": [15.0 + 5.0 * FRAC_1_SQRT_2, 15.0 + 5.0 * FRAC_1_SQRT_2, 20]}));
    let middle = setup(&mut s, json!({"edge": [20, 0, 20]}));
    for (id, at) in [(&corner, [60.0, 40.0, 20.0]), (&center, [15.0, 15.0, 20.0]), (&middle, [30.0, 0.0, 20.0])] {
        let is = zero(&mut s, id);
        assert!(close(is, at), "{id}: {is:?}");
    }
    // It is kept as a point of the model, by name, and said so.
    let data = run(&mut s, "cam.data", json!({}))["data"].clone();
    let kept = |k: usize| data["setups"][k]["wcs"]["origin"].clone();
    assert_eq!((kept(0)["kind"].as_str(), kept(1)["kind"].as_str()), (Some("model_point"), Some("model_point")));
    let of = |s: &Session, k: usize| manufacture_selected_origin(s, kept(k)["reference"].as_str().unwrap()).map(|o| (o.kind, o.of));
    assert_eq!(of(&s, 0), Some((OriginKind::Corner, "Plate".to_string())));
    assert_eq!(of(&s, 1), Some((OriginKind::Center, "Plate".to_string())));
    assert_eq!(of(&s, 2), Some((OriginKind::Middle, "Plate".to_string())));

    // A longer, thicker plate with the hole moved: each goes with its own.
    run(&mut s, "timeline.edit", json!({"feature": "Block", "set": {"length": 80, "height": 25}}));
    run(&mut s, "timeline.edit", json!({"feature": "Hole", "set": {"base": [35, 22, -10]}}));
    for (id, at) in [(&corner, [80.0, 40.0, 25.0]), (&center, [35.0, 22.0, 25.0]), (&middle, [40.0, 0.0, 25.0])] {
        let is = zero(&mut s, id);
        assert!(close(is, at), "{id}: {is:?}");
    }
    // Under another name for the body too.
    run(&mut s, "body.rename", json!({"body": "Plate", "name": "Part"}));
    let is = zero(&mut s, &corner);
    assert!(close(is, [80.0, 40.0, 25.0]), "{is:?}");
}

#[test]
fn an_origin_that_is_gone_refuses_the_setup_and_never_takes_the_nearest() {
    let mut s = plate();
    let corner = setup(&mut s, json!({"corner": [60, 40, 20]}));
    let hole = setup(&mut s, json!({"edge": [20, 15, 20]}));
    // A fillet takes the corner: there are two others 3 mm from it.
    run(&mut s, "solid.fillet", json!({"edges": [[60, 40, 10]], "radius": 3, "name": "Round"}));
    let why = refused(&mut s, "cam.setup.measure", json!({"id": corner}));
    assert!(why.contains("the corner selected on 'Plate' is not found") && why.contains("select it again"), "{why}");
    // Nothing is made from it, and what is asked of the other setup is answered.
    for (command, params) in [
        ("cam.setup.holes", json!({"id": corner})),
        ("cam.setup.outline", json!({"id": corner})),
        ("cam.setup.pockets", json!({"id": corner})),
        ("cam.setup.sheet", json!({"setup": corner})),
    ] {
        let why = refused(&mut s, command, params);
        assert!(why.contains("not found"), "{command}: {why}");
    }
    assert!(crate::cmd::manufacture_view(&s, Some(&corner)).is_err_and(|why| why.contains("not found")));
    assert!(close(zero(&mut s, &hole), [15.0, 15.0, 20.0]));
    // Its other fields can still be changed, but not to the same lost point.
    run(&mut s, "cam.setup.edit", json!({"id": corner, "name": "Top side"}));
    let lost = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["wcs"].clone();
    assert!(refused(&mut s, "cam.setup.edit", json!({"id": corner, "wcs": lost})).contains("not found"));
    // The corner back, the zero is back; another point selected, it is there.
    run(&mut s, "timeline.delete", json!({"feature": "Round"}));
    assert!(close(zero(&mut s, &corner), [60.0, 40.0, 20.0]));
    run(&mut s, "cam.setup.edit", json!({"id": corner, "wcs": selected(json!({"corner": [0, 0, 0]}))}));
    assert!(close(zero(&mut s, &corner), [0.0, 0.0, 0.0]));
    // The hole gone, the center of its edge is.
    run(&mut s, "timeline.delete", json!({"feature": "Hole"}));
    let why = refused(&mut s, "cam.setup.measure", json!({"id": hole}));
    assert!(why.contains("the center of the round edge selected on 'Plate' is not found"), "{why}");
}

#[test]
fn an_origin_selected_on_a_sketch_follows_its_point() {
    let mut s = plate();
    let sketch = run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Zero"}))["sketch"].as_u64().unwrap();
    run(&mut s, "sketch.point", json!({"point": [12, 7], "id": "here"}));
    run(&mut s, "sketch.finish", json!({}));
    let id = setup(&mut s, json!({"sketch": sketch, "point": "here"}));
    assert!(close(zero(&mut s, &id), [12.0, 7.0, 0.0]));
    let words = run(&mut s, "cam.setup.sheet", json!({"setup": id}));
    assert!(words.to_string().contains("the point here of &#39;Zero&#39;"), "{words}");
    // Nothing that is not there is taken, and a sketch that goes takes the zero with it.
    for on in [json!({"sketch": sketch, "point": "there"}), json!({"sketch": 9999, "point": "here"}), json!({"sketch": sketch})] {
        refused(&mut s, "cam.setup.create", json!({"wcs": selected(on)}));
    }
    run(&mut s, "timeline.delete", json!({"feature": "Zero"}));
    let why = refused(&mut s, "cam.setup.measure", json!({"id": id}));
    assert!(why.contains("is not found (the sketch is gone)"), "{why}");
}

#[test]
fn only_what_an_origin_can_follow_is_taken() {
    let mut s = plate();
    for (on, why) in [
        (json!({}), "select one thing"),
        (json!({"corner": [0, 0, 0], "edge": [30, 0, 0]}), "select one thing"),
        (json!({"corner": [30, 20, 20]}), "no corner of a solid there"),
        (json!({"corner": [0, 0, 0], "body": "Other"}), "no body 'Other'"),
        (json!({"edge": [30, 20, 20]}), "no edge of a solid there"),
        // Where three edges meet.
        (json!({"edge": [0, 0, 20]}), "more than one edge there"),
        (json!({"corner": [1e300, 0, 0]}), "no corner"),
        (json!({"edge": "here"}), ""),
        (json!({"corner": [0, 0]}), ""),
        (json!({"face": [30, 20, 20]}), "unknown field"),
    ] {
        let said = refused(&mut s, "cam.setup.create", json!({"wcs": selected(on.clone())}));
        assert!(said.contains(why), "{on}: {said}");
    }
    // Two bodies with a corner at one place: which has to be said.
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10, "corner": [60, 40, 20], "operation": "new_body", "body_name": "Other"}));
    assert!(refused(&mut s, "cam.setup.create", json!({"wcs": selected(json!({"corner": [60, 40, 20]}))})).contains("give its body"));
    let id = setup(&mut s, json!({"corner": [60, 40, 20], "body": "Plate"}));
    assert!(close(zero(&mut s, &id), [60.0, 40.0, 20.0]));
    // A reference that is none of ours, or is out of range, is refused and never panics.
    for reference in [
        "vertex:1",
        "{}",
        "[]",
        "null",
        r#"{"on":"corner"}"#,
        r#"{"on":"corner","body":"Plate","name":"","was":[0,0,0]}"#,
        r#"{"on":"center","body":"Plate","edge":"~~~1","was":[1e308,-1e308,0]}"#,
        r#"{"on":"middle","body":"","edge":"|","was":[0,0,0]}"#,
        r#"{"on":"sketch","sketch":18446744073709551615,"point":":"}"#,
    ] {
        let wcs = json!({"origin": {"kind": "model_point", "reference": reference}, "orientation": {"kind": "model"}});
        let why = refused(&mut s, "cam.setup.create", json!({"wcs": wcs}));
        assert!(why.contains("select it again"), "{reference}: {why}");
    }
}

#[test]
fn an_origin_is_selected_on_the_model_as_it_is_now() {
    // Right after a change. (That a model left stale by a live drag is brought up to date first is
    // `commands_that_measure_the_model_bring_it_up_to_date_first`, in cam_tests.rs.)
    let mut s = plate();
    run(&mut s, "timeline.edit", json!({"feature": "Block", "set": {"length": 90}}));
    let on = |corner: [i32; 3]| json!({"wcs": selected(json!({"corner": corner}))});
    assert!(refused(&mut s, "cam.setup.create", on([60, 40, 20])).contains("no corner"));
    run(&mut s, "cam.setup.create", on([90, 40, 20]));
    assert!(close(zero(&mut s, "setup-1"), [90.0, 40.0, 20.0]));
    run(&mut s, "timeline.edit", json!({"feature": "Block", "set": {"length": 70}}));
    assert!(refused(&mut s, "cam.setup.edit", json!({"id": "setup-1", "wcs": selected(json!({"corner": [90, 0, 20]}))})).contains("no corner"));
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "wcs": selected(json!({"corner": [70, 0, 20]}))}));
    assert!(close(zero(&mut s, "setup-1"), [70.0, 0.0, 20.0]));
}

#[test]
fn one_of_several_alike_is_taken_only_where_it_was() {
    // The rule itself, whatever the model: a point told apart from others only by where it lies.
    assert!(["F1:side~1", "a|b~12"].iter().all(|name| numbered(name)));
    assert!(["F1:side", "a~b", "a~", "~", ""].iter().all(|name| !numbered(name)));
    let mut near = vec![(0.5, "far"), (1e-3, "second"), (0.0, "first")];
    assert_eq!(one_nearest(near.clone(), "corner"), Ok("first"));
    near.push((1e-9, "as near"));
    assert!(one_nearest(near, "corner").is_err_and(|why| why.contains("more than one corner")));
    assert!(one_nearest(vec![(1.0, "far")], "edge").is_err_and(|why| why.contains("no edge")));
    assert!(one_nearest(vec![(f64::NAN, "nowhere")], "edge").is_err());
}

#[test]
fn everything_made_from_a_setup_has_its_one_zero() {
    let mut s = plate();
    let geometry = json!({
        "diameter": 10.0, "corner_radius": 0.0, "flute_length": 40.0, "shoulder_length": 0.0, "overall_length": 90.0,
        "shank_diameter": 10.0, "tip_angle": 2.0594885, "tip_diameter": 0.0, "thread_pitch": 0.0
    });
    run(
        &mut s,
        "cam.tool.create",
        json!({"tool": {
            "number": 1, "name": "10 mm drill", "kind": "drill", "geometry": geometry, "flutes": 2,
            "holder": {"stick_out": 60.0, "segments": []}, "length_offset": 1, "diameter_offset": 1, "coolant": "off",
            "cutting_data": [], "overrides": {"rpm": 1000.0, "feed": null}
        }}),
    );
    let params = json!({"wcs": selected(json!({"corner": [60, 40, 20], "body": "Plate"}))});
    let previewed = crate::cmd::manufacture_setup_preview(&s, "cam.setup.create", &params).unwrap();
    let id = run(&mut s, "cam.setup.create", params)["id"].as_str().unwrap().to_string();
    let drill = json!({"picked": [[15, 20, 10]], "depth": 5, "cycle": {"type": "drill", "dwell": 0}, "rpm": 1000, "feed": 100});
    let op = run(&mut s, "cam.op.drill", json!({"setup": id, "tool": 1, "drill": drill}))["id"].clone();
    // The hole from the corner, as the plate is made, and as it is made longer.
    for (length, x) in [(60.0, -45.0), (80.0, -65.0)] {
        run(&mut s, "timeline.edit", json!({"feature": "Block", "set": {"length": length}}));
        let corner = [length, 40.0, 20.0];
        assert!(close(zero(&mut s, &id), corner));
        let view = crate::cmd::manufacture_view(&s, Some(&id)).unwrap().unwrap();
        let played = crate::cmd::manufacture_playback(&s, &id, None).unwrap().at(0.0).unwrap().0;
        let simulated = crate::cmd::manufacture_simulation(&s, &id, None).unwrap();
        for (what, placement) in [("view", view.placement), ("playback", played.placement), ("simulation", simulated.placement)] {
            assert!(close([placement.origin.x, placement.origin.y, placement.origin.z], corner), "{what}: {:?}", placement.origin);
        }
        let holes = run(&mut s, "cam.setup.holes", json!({"id": id}));
        assert_eq!(holes["groups"][0]["holes"], json!([[x, -25.0]]), "{holes}");
        let worked = run(&mut s, "cam.op.toolpath", json!({"id": op}));
        let down = worked["toolpath"]["moves"].as_array().unwrap().iter().find(|m| m["kind"] == "drill").unwrap()["to"].clone();
        assert_eq!((down[0].as_f64(), down[1].as_f64()), (Some(x), Some(-25.0)), "{down}");
        let text = run(&mut s, "cam.post", json!({"setup": id, "post": "haas_mill", "units": "mm"}))["text"].as_str().unwrap().to_string();
        assert!(text.contains(&format!("X{x:.0}. Y-25.")), "{text}");
        assert!(run(&mut s, "cam.setup.sheet", json!({"setup": id})).to_string().contains("the corner selected on &#39;Plate&#39;"));
    }
    assert!(close([previewed.origin.x, previewed.origin.y, previewed.origin.z], [60.0, 40.0, 20.0]));
}

#[test]
fn a_click_selects_the_very_edge_clicked_though_its_point_is_only_near_it() {
    let mut s = plate();
    // A hole of 10 whose rim is broken by 0.1: two round edges 0.1 apart.
    run(&mut s, "solid.chamfer", json!({"edges": [[20, 15, 20]], "distance": 0.1}));
    let st = s.world_state().unwrap();
    let body = st.bodies.iter().find(|b| b.name == "Plate").unwrap();
    let rims: Vec<(usize, kernel::EdgeCircle)> =
        (0..body.body.record().edges.len()).filter_map(|k| kernel::edge_circle(&body.body, k).map(|c| (k, c))).collect();
    let mut tried = 0;
    for (index, circle) in rims {
        // Off it by far more than the rims are apart, as a chord of the edge drawn coarsely is.
        let on = kernel::edge_middle(&body.body, index).unwrap().unwrap();
        let point =
            Vec3 { x: on.x + 0.5 * (circle.center.x - on.x) / circle.radius, y: on.y + 0.5 * (circle.center.y - on.y) / circle.radius, z: on.z };
        let clicked = manufacture_click_origin(&s, &Sel::Edge { body: "Plate".into(), index, point }).unwrap();
        assert_eq!((clicked.kind, clicked.of.as_str()), (OriginKind::Center, "Plate"));
        let found = find(&s, &clicked.reference).unwrap();
        assert!(measure::apart_in_space(found.0, circle.center) < 1e-9 && found.1.is_none(), "{found:?}");
        tried += 1;
        // One that is no longer there, or is another now, is not taken.
        let far = Vec3 { x: point.x + 50.0, ..point };
        assert!(manufacture_click_origin(&s, &Sel::Edge { body: "Plate".into(), index, point: far }).is_err_and(|why| why.contains("click again")));
    }
    assert_eq!(tried, 3, "the rim's two edges and the one at the bottom");
    for sel in [
        Sel::Edge { body: "Plate".into(), index: usize::MAX, point: Vec3::ZERO },
        Sel::Edge { body: "Gone".into(), index: 0, point: Vec3::ZERO },
        Sel::Edge { body: "Plate".into(), index: 0, point: Vec3 { x: f64::NAN, ..Vec3::ZERO } },
        Sel::Vertex { body: String::new(), point: Vec3::ZERO },
        Sel::Vertex { body: "Plate".into(), point: Vec3 { x: f64::NAN, ..Vec3::ZERO } },
        Sel::Face { body: "Plate".into(), index: 0, point: Vec3::ZERO },
        Sel::ExternalSketchPoint { sketch: u64::MAX, id: "~".into() },
    ] {
        assert!(manufacture_click_origin(&s, &sel).is_err(), "{sel:?}");
    }
    let corner = manufacture_click_origin(&s, &Sel::Vertex { body: "Plate".into(), point: Vec3 { x: 60.0, y: 0.0, z: 20.0 } }).unwrap();
    assert_eq!((corner.kind, find(&s, &corner.reference).unwrap().0), (OriginKind::Corner, Vec3 { x: 60.0, y: 0.0, z: 20.0 }));
}
