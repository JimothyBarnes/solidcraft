use super::*;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// An insert tool: `shape`, inscribed circle `ic`, thickness `t`, nose radius `r` (mm), in a holder of cutting edge angle `kr`.
fn insert(shape: InsertShape, ic: f64, t: f64, r: f64, kr: f64) -> TurningTool {
    TurningTool {
        kind: TurningKind::Insert,
        side: TurningSide::Outside,
        hand: Hand::Right,
        insert: Some(Insert { shape, inscribed: ic, thickness: t, nose_radius: r, clearance: 0.0 }),
        blade: None,
        thread: None,
        holder: TurningHolder { cutting_edge_angle: kr, shank_width: 20.0, shank_height: 20.0, length: 125.0, overhang: 5.0 },
    }
}

/// CNMG 432 = CNMG 120408: a C insert, 1/2 in across its inscribed circle, 3/16 in thick, 1/32 in at its nose.
fn cnmg432(kr: f64) -> TurningTool {
    insert(InsertShape::C, 12.7, 3.0 * 25.4 / 16.0, 25.4 / 32.0, kr)
}

#[test]
fn an_inserts_edge_follows_its_shape_and_inscribed_circle() {
    // Worked out by hand (`research/turning.md` §1; Kyocera's table agrees): a rhombus ic / sin ε, a triangle ic·√3, a square
    // ic, a trigon ic/2 · sin 60° / (sin 40° · sin 80°).
    let cases = [
        (InsertShape::C, 12.7, 12.896),
        (InsertShape::D, 12.7, 15.504),
        (InsertShape::V, 9.525, 16.606),
        (InsertShape::T, 9.525, 16.498),
        (InsertShape::W, 12.7, 8.687),
        (InsertShape::S, 12.7, 12.7),
    ];
    for (shape, ic, edge) in cases {
        assert!(close(shape.edge_length(ic), edge, 5e-4), "{shape:?}: {}", shape.edge_length(ic));
    }
    assert_eq!(InsertShape::of_letter('v'), Some(InsertShape::V));
    assert_eq!(InsertShape::R.corner_angle(), None);
}

#[test]
fn an_inserts_code_is_said_metric_and_inch() {
    assert_eq!(cnmg432(95.0).iso_code().as_deref(), Some("CNMG 120408 / CNMG 432"));
    // DNMG 150608 is DNMG 442 in inches (0.8 mm at its nose against 1/32 in); one 4 mm thick has no inch form.
    let dnmg = insert(InsertShape::D, 12.7, 6.35, 0.8, 93.0);
    assert_eq!(dnmg.iso_code().as_deref(), Some("DNMG 150608 / DNMG 442"));
    let thin = insert(InsertShape::D, 12.7, 4.0, 0.8, 93.0);
    assert_eq!(thin.iso_code().as_deref(), Some("DNMG 150408"));
}

#[test]
fn the_trailing_edge_angle_is_what_the_holder_and_the_insert_leave() {
    // κr' = 180° − κr − ε (`research/turning.md` §2): a CNMG in a 95° holder 5°, a DNMG in a 93° one 32°, a VNMG in a 93° one
    // 52°, a VNMG in a neutral 72.5° one 72.5°.
    for (tool, trailing) in [
        (cnmg432(95.0), 5.0),
        (insert(InsertShape::D, 12.7, 4.76, 0.8, 93.0), 32.0),
        (insert(InsertShape::V, 9.525, 4.76, 0.4, 93.0), 52.0),
        (insert(InsertShape::V, 9.525, 4.76, 0.4, 72.5), 72.5),
    ] {
        assert!(tool.trailing_edge_angle().is_some_and(|t| close(t, trailing, 1e-9)), "{:?}", tool.trailing_edge_angle());
    }
    // A square insert in a 107.5° holder would cut into the part behind its corner.
    assert!(insert(InsertShape::S, 12.7, 4.76, 0.8, 107.5).validate().is_err());
}

#[test]
fn the_tip_direction_follows_side_and_hand() {
    let mut tool = cnmg432(95.0);
    assert_eq!(tool.tip_direction(), 3);
    tool.side = TurningSide::Inside;
    assert_eq!(tool.tip_direction(), 2);
    tool.hand = Hand::Left;
    assert_eq!(tool.tip_direction(), 1);
    tool.side = TurningSide::Outside;
    assert_eq!(tool.tip_direction(), 4);
}

#[test]
fn an_outside_inserts_outline_is_behind_and_above_its_imaginary_tip() {
    // A CNMG 432 in a 95° holder: both its edges rise from the corner (at 85° and 5° from Z), so the insert lies wholly at
    // Z ≥ 0 and X ≥ 0 of its imaginary tip, touches both tangent lines through it, and its nearest point to it is on the nose,
    // r(√2 − 1) away. Its far corner is one edge's length out along each edge: 12.896 mm.
    let tool = cnmg432(95.0);
    let r = 25.4 / 32.0;
    assert_eq!(tool.nose_centre(), Zx { z: r, x: r });
    let outline = tool.insert_outline();
    assert!(outline.iter().all(|p| p.z >= -1e-9 && p.x >= -1e-9), "{outline:?}");
    let (min_z, min_x) = outline.iter().fold((f64::INFINITY, f64::INFINITY), |(z, x), p| (z.min(p.z), x.min(p.x)));
    assert!(close(min_z, 0.0, 1e-9) && close(min_x, 0.0, 1e-9), "{min_z} {min_x}");
    let nearest = outline.iter().map(|p| p.z.hypot(p.x)).fold(f64::INFINITY, f64::min);
    // (Drawn in straight pieces about 11° each, it stays a little farther than the true circle's, never nearer.)
    assert!(nearest >= r * (2f64.sqrt() - 1.0) - 1e-9 && nearest <= r * (2f64.sqrt() - 1.0) + 0.02, "{nearest}");
    let farthest = outline.iter().map(|p| p.z.hypot(p.x)).fold(0.0, f64::max);
    let reach = 2.0 * 12.896 * (40f64.to_radians()).cos();
    assert!(close(farthest, reach, 0.5), "{farthest} against about {reach}");
    // Inside, on a boring bar: the mirror in X.
    let mut bar = tool.clone();
    bar.side = TurningSide::Inside;
    assert!(bar.insert_outline().iter().all(|p| p.x <= 1e-9));
    // Its holder: the shank's side toward the cut 5 mm behind the tip, 20 wide, 125 long, up from above the insert.
    let shank = tool.holder_outline();
    let (lo, hi) = shank.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.z), hi.max(p.z)));
    assert!(close(lo, 5.0, 1e-9) && close(hi, 25.0, 1e-9), "{shank:?}");
}

#[test]
fn a_blade_and_a_thread_insert_have_their_tips_where_a_control_takes_them() {
    // A 3 mm grooving blade with 0.2 mm corners, cutting 12 deep: its end from Z 0 to 3, its bottom at X 0.
    let blade =
        TurningTool { kind: TurningKind::Groove, insert: None, blade: Some(Blade { width: 3.0, depth: 12.0, corner_radius: 0.2 }), ..cnmg432(90.0) };
    blade.validate().unwrap();
    let o = blade.insert_outline();
    let (min_z, max_z, min_x) = o.iter().fold((f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY), |(a, b, c), p| (a.min(p.z), b.max(p.z), c.min(p.x)));
    assert!(close(min_z, 0.0, 1e-9) && close(max_z, 3.0, 1e-9) && close(min_x, 0.0, 1e-9), "{o:?}");
    // A 60° thread insert with a 0.1 mm point: the middle of its point at the origin, its tip direction 8.
    let thread = TurningTool {
        kind: TurningKind::Thread,
        insert: None,
        thread: Some(ThreadProfile { angle: 60.0, nose_radius: 0.1, min_pitch: 0.5, max_pitch: 3.0 }),
        ..cnmg432(90.0)
    };
    thread.validate().unwrap();
    assert_eq!(thread.tip_direction(), 8);
    let o = thread.insert_outline();
    let bottom = o.iter().min_by(|a, b| a.x.total_cmp(&b.x)).copied().unwrap_or_default();
    assert!(close(bottom.x, 0.0, 1e-9) && close(bottom.z, 0.0, 1e-3), "{bottom:?}");
    // Each flank at 30° from X, from the sharp point the nose rounds off (r below the nose's bottom on a 60° profile: the
    // centre is r / sin 30° = 2r above it): its width grows as tan 30° of its height above that point, each side.
    let top = o.iter().map(|p| p.x).fold(0.0, f64::max);
    let width = o.iter().map(|p| p.z).fold(0.0, f64::max) - o.iter().map(|p| p.z).fold(0.0, f64::min);
    assert!(close(width, 2.0 * (top + 0.1) * 30f64.to_radians().tan(), 1e-6), "{width} at {top} high");
}

#[test]
fn hostile_turning_tools_are_refused_not_drawn_wrong() {
    let mut tool = cnmg432(95.0);
    for bad in [f64::NAN, -1.0, 0.0, 1e9] {
        tool.holder.shank_width = bad;
        assert!(tool.validate().is_err(), "{bad}");
    }
    let mut tool = cnmg432(95.0);
    tool.insert = Some(Insert { nose_radius: 7.0, ..tool.insert.unwrap() });
    assert!(tool.validate().is_err(), "a nose radius past half the inscribed circle");
    let mut tool = cnmg432(95.0);
    tool.blade = Some(Blade { width: 3.0, depth: 10.0, corner_radius: 0.2 });
    assert!(tool.validate().is_err(), "an insert and a blade");
}

#[test]
fn an_inserts_code_is_read_back_as_it_is_said() {
    // Each preset's code, said and read back, gives the insert it was said from (the thickness to ISO's two places).
    for (tool, said) in [
        (cnmg432(95.0), "CNMG 120408 / CNMG 432"),
        (insert(InsertShape::D, 12.7, 6.35, 0.8, 93.0), "DNMG 150608 / DNMG 442"),
        (insert(InsertShape::V, 9.525, 4.7625, 0.79375, 93.0), "VNMG 160408 / VNMG 332"),
    ] {
        assert_eq!(tool.iso_code().as_deref(), Some(said));
        let i = tool.insert.unwrap();
        for code in said.split(" / ") {
            let read = read_insert_code(code);
            assert_eq!((read.shape, read.clearance), (Some(i.shape), Some(0.0)), "{code}");
            assert!(read.inscribed.is_some_and(|ic| close(ic, i.inscribed, 1e-9)), "{code}: {read:?}");
            assert!(read.thickness.is_some_and(|t| close(t, i.thickness, 0.03)), "{code}: {read:?}");
            assert!(read.nose_radius.is_some_and(|r| close(r, i.nose_radius, 0.01)), "{code}: {read:?}");
        }
    }
    // A positive insert 5/32 in thick: CCMT 09T304, its inch form CCMT 32.51; a suffix and lower case are passed over.
    let ccmt =
        TurningTool { insert: Some(Insert { clearance: 7.0, ..insert(InsertShape::C, 9.525, 3.97, 0.4, 95.0).insert.unwrap() }), ..cnmg432(95.0) };
    assert_eq!(ccmt.iso_code().as_deref(), Some("CCMT 09T304"));
    let read = read_insert_code("ccmt 09t304-pm");
    assert_eq!((read.shape, read.clearance, read.thickness), (Some(InsertShape::C), Some(7.0), Some(3.97)));
    assert!(read.inscribed.is_some_and(|ic| close(ic, 9.525, 1e-9)) && read.nose_radius.is_some_and(|r| close(r, 0.4, 1e-9)));
    let inch = read_insert_code("CCMT 32.51");
    assert!(inch.thickness.is_some_and(|t| close(t, 3.96875, 1e-9)) && inch.nose_radius.is_some_and(|r| close(r, 0.396875, 1e-9)));
    // Half a code, or nonsense, gives what it can and no more.
    assert_eq!(read_insert_code("CNMG 4"), InsertCode { shape: Some(InsertShape::C), clearance: Some(0.0), ..InsertCode::default() });
    for junk in ["", "X", "ÄÖÜ 120408", "CNMG 999999", "CNMG 0.0.0", "C🙂MG 432"] {
        let read = read_insert_code(junk);
        assert!(read.inscribed.is_none_or(f64::is_finite) && read.nose_radius.is_none_or(f64::is_finite), "{junk}: {read:?}");
    }
}

#[test]
fn an_outline_thinned_for_drawing_keeps_its_corners_and_drops_its_crowd() {
    // A CNMG's outline at 1 mm a pixel: its nose (0.79 mm across its pieces) is one point or two, its far corners all kept.
    let outline = cnmg432(95.0).insert_outline();
    let thin = thinned(&outline, 1.0);
    assert!(thin.len() >= 4 && thin.len() < outline.len(), "{} of {}", thin.len(), outline.len());
    for pair in thin.windows(2) {
        assert!((pair[0].z - pair[1].z).hypot(pair[0].x - pair[1].x) >= 1.0, "{pair:?}");
    }
    // Too coarse to keep three: the outline as it was, never a line or a point.
    assert_eq!(thinned(&outline, 1e6).len(), outline.len());
    assert!(thinned(&[], 1.0).is_empty());
}
