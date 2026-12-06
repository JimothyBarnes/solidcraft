use super::*;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry};
use crate::toolpath::Coolant;

/// A 10 mm, 3-flute flat end mill with no cutting data and a speed of its own, 5000 rev/min.
fn own_speed() -> Tool {
    Tool {
        id: None,
        number: 1,
        name: "10 mm flat end mill".into(),
        kind: ToolKind::FlatEndMill,
        geometry: ToolGeometry {
            diameter: 10.0,
            corner_radius: 0.0,
            flute_length: 22.0,
            shoulder_length: 0.0,
            overall_length: 72.0,
            shank_diameter: 10.0,
            tip_angle: 0.0,
            tip_diameter: 0.0,
            thread_pitch: 0.0,
        },
        flutes: 3,
        holder: Holder { stick_out: 32.0, segments: vec![] },
        length_offset: 1,
        diameter_offset: 1,
        coolant: Coolant::Off,
        cutting_data: vec![],
        overrides: Overrides { rpm: Some(5000.0), feed: None },
        turning: None,
    }
}

const CUT: Engagement = Engagement { axial: 2.0, radial: 10.0 };

#[test]
fn a_feed_given_alone_takes_the_tools_own_speed_where_it_has_no_data_for_the_stock() {
    let tool = own_speed();
    for material in [None, Some("aluminium")] {
        let f = op_feeds(&tool, CUT, material, 12_000.0, None, Some(600.0)).unwrap();
        assert_eq!((f.rpm, f.feed, f.plunge_feed), (5000.0, 600.0, 600.0 * TYPED_PLUNGE_FACTOR));
        assert!(f.notes.is_empty(), "{:?}", f.notes);
    }
    // The machine's top speed caps it, and the operation says so; a speed it gives itself is used.
    let f = op_feeds(&tool, CUT, None, 4000.0, None, Some(600.0)).unwrap();
    assert!(f.rpm == 4000.0 && f.notes.len() == 1 && f.notes[0].contains("capped at 4000"), "{:?}", f.notes);
    assert_eq!(op_feeds(&tool, CUT, None, 12_000.0, Some(3000.0), Some(600.0)).unwrap().rpm, 3000.0);
    // Without a feed there is still none to go by; nor a speed, without the tool's own.
    assert!(op_feeds(&tool, CUT, None, 12_000.0, None, None).is_err());
    let plain = Tool { overrides: Overrides::default(), ..tool };
    assert!(op_feeds(&plain, CUT, None, 12_000.0, None, Some(600.0)).is_err());
}

#[test]
fn the_tools_own_speed_wins_over_its_data_and_the_feed_keeps_the_chip() {
    // 0.05 mm a tooth on three teeth at 5000 rev/min, whatever the surface speed says.
    let data = CuttingData { material: "aluminium".into(), surface_speed: 200.0, chip_load: 0.05, plunge_factor: 0.5, ramp_factor: 0.5 };
    let tool = Tool { cutting_data: vec![data], ..own_speed() };
    let f = op_feeds(&tool, CUT, Some("aluminium"), 12_000.0, None, None).unwrap();
    assert!(f.rpm == 5000.0 && (f.feed - 750.0).abs() < 1e-9, "{} rev/min, {} mm/min", f.rpm, f.feed);
}

#[test]
fn hostile_speeds_and_feeds_never_panic() {
    for bad in [f64::NAN, f64::INFINITY, -1.0, 0.0] {
        let tool = Tool { overrides: Overrides { rpm: Some(bad), feed: None }, ..own_speed() };
        assert!(op_feeds(&tool, CUT, None, 12_000.0, None, Some(600.0)).is_err(), "{bad}");
        let _ = op_feeds(&own_speed(), CUT, None, bad, None, Some(bad));
    }
}
