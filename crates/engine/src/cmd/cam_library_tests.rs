use serde_json::{Value, json};

use crate::Session;

fn tool(number: u32, diameter: f64) -> Value {
    json!({
        "number": number, "name": format!("{diameter} mm flat"), "kind": "flat_end_mill",
        "geometry": {"diameter": diameter, "corner_radius": 0.0, "flute_length": 18.0, "shoulder_length": 0.0, "overall_length": 60.0,
                     "shank_diameter": diameter, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0},
        "flutes": 3, "holder": {"stick_out": 25.0, "segments": []}, "length_offset": number, "diameter_offset": number,
        "coolant": "flood", "cutting_data": [], "overrides": {"rpm": null, "feed": null}
    })
}

fn run(s: &mut Session, id: &str, params: Value) -> Value {
    s.execute(id, &params).unwrap_or_else(|e| panic!("{id} {params}: {e}"))
}

fn refused(s: &mut Session, id: &str, params: Value) -> String {
    match s.execute(id, &params) {
        Ok(v) => panic!("{id} {params} was accepted: {v}"),
        Err(e) => e.to_string(),
    }
}

/// A fresh folder for one test's files.
fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("solidcraft-cam-library-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn statuses(listed: &Value) -> Vec<(u64, String)> {
    listed["tools"].as_array().unwrap().iter().map(|t| (t["number"].as_u64().unwrap(), t["status"].as_str().unwrap().to_string())).collect()
}

#[test]
fn a_library_exports_reads_back_and_imports_into_another_design() {
    let dir = folder("round-trip");
    let file = dir.join("vf4.json").to_string_lossy().to_string();
    let mut shop = Session::default();
    run(&mut shop, "cam.tool.create", json!({"tool": tool(1, 6.0)}));
    run(&mut shop, "cam.tool.create", json!({"tool": tool(2, 10.0)}));
    let exported = run(&mut shop, "cam.library.export", json!({"path": file, "name": "VF-4 tools"}));
    assert_eq!(exported["tools"], 2);
    // The file is a readable tool library.
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"name\": \"VF-4 tools\"") && text.contains("\"number\": 2"));
    assert_eq!(statuses(&run(&mut shop, "cam.library.read", json!({"path": file}))), vec![(1, "same".into()), (2, "same".into())]);
    // Another design takes one of them.
    let mut other = Session::default();
    assert_eq!(statuses(&run(&mut other, "cam.library.read", json!({"path": file}))), vec![(1, "new".into()), (2, "new".into())]);
    let imported = run(&mut other, "cam.library.import", json!({"path": file, "numbers": [2]}));
    assert_eq!(imported["added"], json!([2]));
    let data = run(&mut other, "cam.data", json!({}));
    assert_eq!(data["data"]["tools"][0]["geometry"]["diameter"], 10.0);
    assert_eq!(data["tools"], 1);
    // Exporting never changes the design.
    assert_eq!(shop.undo.len(), 2);
}

#[test]
fn a_library_that_differs_is_shown_and_updates_only_when_asked() {
    let dir = folder("differs");
    let file = dir.join("lib.json").to_string_lossy().to_string();
    let mut library = Session::default();
    let mut ground = tool(1, 8.0);
    ground["name"] = json!("6 mm flat");
    run(&mut library, "cam.tool.create", json!({"tool": ground}));
    run(&mut library, "cam.tool.create", json!({"tool": tool(3, 3.0)}));
    run(&mut library, "cam.library.export", json!({"path": file}));
    let mut design = Session::default();
    run(&mut design, "cam.tool.create", json!({"tool": tool(1, 6.0)}));
    assert_eq!(statuses(&run(&mut design, "cam.library.read", json!({"path": file}))), vec![(1, "differs".into()), (3, "new".into())]);
    // Without replace a different tool 1 is refused, and nothing is imported.
    let undo = design.undo.len();
    assert!(refused(&mut design, "cam.library.import", json!({"path": file})).contains("tool 1 differs"));
    assert_eq!(design.undo.len(), undo);
    assert_eq!(run(&mut design, "cam.data", json!({}))["tools"], 1);
    // With replace it is the "library differs: update?" answer.
    let imported = run(&mut design, "cam.library.import", json!({"path": file, "replace": true}));
    assert_eq!((imported["added"].clone(), imported["updated"].clone()), (json!([3]), json!([1])));
    assert_eq!(run(&mut design, "cam.data", json!({}))["data"]["tools"][0]["geometry"]["diameter"], 8.0);
    // And it is one undo step.
    design.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(run(&mut design, "cam.data", json!({}))["data"]["tools"][0]["geometry"]["diameter"], 6.0);
}

#[test]
fn files_are_checked_and_never_overwritten_by_surprise() {
    let dir = folder("files");
    let file = dir.join("lib.json").to_string_lossy().to_string();
    let mut s = Session::default();
    run(&mut s, "cam.tool.create", json!({"tool": tool(1, 6.0)}));
    run(&mut s, "cam.library.export", json!({"path": file}));
    assert!(refused(&mut s, "cam.library.export", json!({"path": file})).contains("could not write the tool library"));
    run(&mut s, "cam.library.export", json!({"path": file, "overwrite": true}));
    let txt = dir.join("lib.txt").to_string_lossy().to_string();
    assert!(refused(&mut s, "cam.library.export", json!({"path": txt})).contains(".json"));
    let missing = dir.join("none.json").to_string_lossy().to_string();
    assert!(refused(&mut s, "cam.library.read", json!({"path": missing})).contains("could not read"));
    assert!(refused(&mut s, "cam.library.import", json!({"path": file, "numbers": [9]})).contains("no tool 9"));
    // Hostile files are refused when read.
    for (name, text) in [
        ("broken.json", "{ not json"),
        ("format.json", r#"{"format": 9, "name": "x", "tools": []}"#),
        ("extra.json", r#"{"format": 1, "name": "x", "tools": [], "run": "rm -rf"}"#),
    ] {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        let e = refused(&mut s, "cam.library.read", json!({"path": path.to_string_lossy()}));
        assert!(e.contains("tool library"), "{name}: {e}");
    }
}

#[test]
fn a_form_lists_a_library_as_the_read_command_does_and_says_why_it_cannot() {
    let dir = folder("form");
    let file = dir.join("mill.json").to_string_lossy().to_string();
    let mut shop = Session::default();
    for (number, diameter) in [(1, 6.0), (2, 10.0)] {
        run(&mut shop, "cam.tool.create", json!({"tool": tool(number, diameter)}));
    }
    run(&mut shop, "cam.library.export", json!({"path": file, "name": "Mill"}));
    // A design with tool 2 as it is in the library and another tool 1.
    let mut s = Session::default();
    run(&mut s, "cam.tool.create", json!({"tool": tool(1, 8.0)}));
    run(&mut s, "cam.tool.create", json!({"tool": tool(2, 10.0)}));
    let listed = crate::cmd::manufacture_library(&s.doc, &file).unwrap();
    assert_eq!(serde_json::to_value(&listed).unwrap(), run(&mut s, "cam.library.read", json!({"path": file})));
    assert_eq!((listed.name.as_str(), listed.tools.len(), listed.tools[0].diameter), ("Mill", 2, 6.0));
    assert_eq!(statuses(&serde_json::to_value(&listed).unwrap()), [(1, "beside".to_string()), (2, "same".to_string())]);
    // What can't be read is said without the command's name.
    for (path, expect) in [
        (dir.join("none.json").to_string_lossy().to_string(), "could not read the tool library"),
        ("tools.txt".to_string(), "a tool library is a .json file"),
        (String::new(), "invalid library path"),
    ] {
        let said = crate::cmd::manufacture_library(&s.doc, &path).unwrap_err();
        assert!(said.contains(expect) && !said.contains("cam.library.read"), "{path:?}: {said:?}");
    }
}

#[test]
fn a_library_never_replaces_a_tool_for_its_number_alone() {
    let dir = folder("beside");
    let file = dir.join("lib.json").to_string_lossy().to_string();
    let changed = |number: u32, diameter: f64, changes: &[(&str, Value)]| {
        let mut tool = tool(number, diameter);
        changes.iter().for_each(|(key, value)| tool[*key] = value.clone());
        tool
    };
    // The design's tool 1 is a 6 mm flat end mill, and an operation has it. What the library's tool 1 is to it.
    let cases = [
        ("the same", changed(1, 6.0, &[]), "same"),
        ("another name", changed(1, 6.0, &[("name", json!("Roughing"))]), "differs"),
        ("another size by the same name", changed(1, 8.0, &[("name", json!("6 mm flat"))]), "differs"),
        ("another holder", changed(1, 6.0, &[("holder", json!({"stick_out": 30.0, "segments": []}))]), "differs"),
        ("another name and size", changed(1, 8.0, &[]), "beside"),
        ("another kind", changed(1, 6.0, &[("kind", json!("reamer")), ("name", json!("6 mm flat"))]), "beside"),
        ("another number", changed(2, 6.0, &[]), "new"),
    ];
    let toolpath = json!({"start": [0, 0, 5], "moves": [{"kind": "rapid", "to": [1, 0, 5]}]});
    for (what, theirs, status) in cases {
        let mut design = Session::default();
        run(&mut design, "solid.box", json!({"length": 20, "width": 20, "height": 10, "corner": [0, 0, 0]}));
        run(&mut design, "cam.tool.create", json!({"tool": tool(1, 6.0)}));
        run(&mut design, "cam.setup.create", json!({}));
        run(&mut design, "cam.op.manual", json!({"setup": "setup-1", "tool": 1, "toolpath": toolpath}));
        let text = json!({"format": 1, "name": "x", "tools": [theirs]}).to_string();
        std::fs::write(&file, text).unwrap_or_else(|e| panic!("{what}: {e}"));
        let listed = run(&mut design, "cam.library.read", json!({"path": file}));
        assert_eq!(listed["tools"][0]["status"], status, "{what}");
        let before = design.undo.len();
        if status == "differs" {
            assert!(refused(&mut design, "cam.library.import", json!({"path": file})).contains("tool 1 differs"), "{what}");
            assert_eq!(design.undo.len(), before, "{what}");
        }
        let done = run(&mut design, "cam.library.import", json!({"path": file, "replace": true}));
        let data = run(&mut design, "cam.data", json!({}))["data"].clone();
        let tools = data["tools"].as_array().unwrap();
        // The operation's tool is the one it had, with the library's changes only where it is that one.
        let used = &data["setups"][0]["operations"][0]["tool"];
        let its = tools.iter().find(|t| t.get("id").unwrap_or(&t["number"]) == used).unwrap_or_else(|| panic!("{what}: {data}"));
        let mut its = its.clone();
        its.as_object_mut().unwrap().remove("id");
        let of = |key: &str| done[key].as_array().unwrap().len();
        let expected = match status {
            "same" => (1, 0, 0, 1),
            "differs" => (1, 0, 1, 0),
            _ => (2, 1, 0, 0),
        };
        assert_eq!((tools.len(), of("added"), of("updated"), of("same")), expected, "{what}: {done}");
        assert!(its == if status == "differs" { theirs } else { tool(1, 6.0) }, "{what}: the operation has {its}");
        assert_eq!(done["notes"].to_string().matches("2 tools have the number 1").count(), usize::from(status == "beside"), "{what}: {done}");
    }
}

#[test]
fn which_tool_of_a_shared_number_a_library_means_is_never_guessed() {
    let dir = folder("shared");
    let file = dir.join("lib.json").to_string_lossy().to_string();
    let named = |name: &str, diameter: f64| {
        let mut tool = tool(5, diameter);
        tool["name"] = json!(name);
        tool
    };
    // Two tools 5 go out to a library with no ids, and come back as the same, in either order.
    let mut design = Session::default();
    run(&mut design, "cam.tool.create", json!({"tool": named("Chamfer", 10.0)}));
    let second = run(&mut design, "cam.tool.create", json!({"tool": named("Spot", 6.0)}));
    assert_eq!((second["number"].as_u64(), second["reference"].as_u64()), (Some(5), Some(100_001)));
    assert!(second["notes"][0].as_str().unwrap().contains("2 tools have the number 5 ('Spot', 'Chamfer')"), "{second}");
    run(&mut design, "cam.library.export", json!({"path": file}));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("\"id\"") && !text.contains("10000"), "{text}");
    let both = run(&mut design, "cam.library.read", json!({"path": file}));
    assert_eq!(statuses(&both), [(5, "same".to_string()), (5, "same".to_string())]);
    assert_eq!((both["tools"][0]["place"].as_u64(), both["tools"][1]["place"].as_u64()), (Some(0), Some(1)));
    // Into an empty design: one of them by its place, then both by their number. The second gives both of them an id.
    let mut other = Session::default();
    assert_eq!(run(&mut other, "cam.library.import", json!({"path": file, "places": [1]}))["added"], json!([5]));
    let names = |s: &mut Session| {
        let data = run(s, "cam.data", json!({}))["data"].clone();
        let tools = data["tools"].as_array().unwrap();
        tools.iter().map(|t| (t["name"].as_str().unwrap().to_string(), t["id"].as_u64())).collect::<Vec<_>>()
    };
    assert_eq!(names(&mut other), [("Spot".to_string(), None)]);
    let done = run(&mut other, "cam.library.import", json!({"path": file, "numbers": [5]}));
    assert_eq!((done["added"].clone(), done["same"].clone(), done["notes"].as_array().unwrap().len()), (json!([5]), json!([5]), 1), "{done}");
    assert_eq!(names(&mut other), [("Spot".to_string(), Some(100_000)), ("Chamfer".to_string(), Some(100_001))]);
    assert!(refused(&mut other, "cam.library.import", json!({"path": file, "places": [2]})).contains("none at place 2"));
    // Each changed: by its own name, or where the name is another one by its own geometry.
    let write = |tools: Vec<Value>| std::fs::write(&file, json!({"format": 1, "name": "x", "tools": tools}).to_string()).unwrap();
    write(vec![named("Spot", 7.0), named("Countersink", 10.0)]);
    assert_eq!(statuses(&run(&mut other, "cam.library.read", json!({"path": file}))), [(5, "differs".to_string()), (5, "differs".to_string())]);
    run(&mut other, "cam.library.import", json!({"path": file, "replace": true}));
    let data = run(&mut other, "cam.data", json!({}))["data"].clone();
    assert_eq!(names(&mut other), [("Spot".to_string(), Some(100_000)), ("Countersink".to_string(), Some(100_001))]);
    assert_eq!((data["tools"][0]["geometry"]["diameter"].as_f64(), data["tools"][1]["geometry"]["diameter"].as_f64()), (Some(7.0), Some(10.0)));
    // One that could be either of two, and two that could be the same one, are none of them. Nothing is changed, also
    // when a tool that could be added comes first.
    let mut twins = Session::default();
    run(&mut twins, "cam.tool.create", json!({"tool": named("Mill", 8.0)}));
    run(&mut twins, "cam.tool.create", json!({"tool": named("Mill", 9.0)}));
    let mut one = Session::default();
    run(&mut one, "cam.tool.create", json!({"tool": named("Mill", 8.0)}));
    for (design, tools) in
        [(&mut twins, vec![tool(1, 3.0), named("Mill", 10.0)]), (&mut one, vec![tool(1, 3.0), named("Mill", 10.0), named("Mill", 11.0)])]
    {
        write(tools.clone());
        let before = run(design, "cam.data", json!({}));
        let listed = statuses(&run(design, "cam.library.read", json!({"path": file})));
        assert!(listed[0].1 == "new" && listed[1..].iter().all(|(_, status)| status == "unclear"), "{listed:?}");
        for replace in [false, true] {
            let why = refused(design, "cam.library.import", json!({"path": file, "replace": replace}));
            assert!(why.contains("which of the design's tools is the library's tool 5 ('Mill') can't be told"), "{why}");
            assert_eq!(run(design, "cam.data", json!({})), before);
        }
        assert_eq!(run(design, "cam.library.import", json!({"path": file, "places": [0]}))["added"], json!([1]));
    }
}
