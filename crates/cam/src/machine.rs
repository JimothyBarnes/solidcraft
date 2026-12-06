//! The machines a setup can be on (decision 0036 of the CAM work), and what the CAM engine knows
//! of one so far: its name, its top spindle speed, which caps the speed an operation works
//! out from its tool's cutting data, and its fastest cutting feed. A toolpath past either, as
//! one whose speed was typed can be, is warned of (decision 0049). Built in for now; machine files a shop writes for its own
//! machines (with their travels, their posts and, for P4, their kinematics) come later.

use crate::feeds::GENERIC_MAX_RPM;
use crate::toolpath::Toolpath;

/// What kind of machine it is (decision 0076 of the CAM work): a setup on a lathe is a turning setup, and a post writes
/// for one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineKind {
    Mill,
    Lathe,
}

/// A machine a setup can be on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Machine {
    /// What a setup names it by (`Setup::machine`).
    pub id: &'static str,
    /// What it is called, as the app shows it: empty for the generic mill and the generic lathe,
    /// whose names are the app's own words.
    pub name: &'static str,
    pub kind: MachineKind,
    /// Its top spindle speed, rev/min.
    pub max_rpm: f64,
    /// The fastest it can cut, mm/min (not its rapids).
    pub max_feed: f64,
}

/// The feed past which a generic mill's toolpath is warned of, mm/min (500 in/min): more than most
/// mills can cut at.
const GENERIC_MAX_FEED: f64 = 12_700.0;

impl Machine {
    /// What to check where `toolpath` turns its spindle faster than this machine can, or cuts,
    /// plunges or drills faster: a warning of either or both, and the speed and the feed stay
    /// as they are.
    pub fn too_fast(&self, toolpath: &Toolpath) -> Option<String> {
        let past = |fastest: Option<f64>, most: f64| fastest.filter(|fastest| *fastest > most * (1.0 + 1e-9));
        let both = |feed: f64| format!("{feed:.0} mm/min ({:.0} in/min)", feed / 25.4);
        let most = match self.kind {
            MachineKind::Mill => "most mills",
            MachineKind::Lathe => "most lathes",
        };
        let of = if self.name.is_empty() { most.to_string() } else { format!("the {}", self.name) };
        let speed = past(toolpath.fastest_spindle(), self.max_rpm)
            .map(|rpm| format!("a spindle speed of {rpm:.0} rpm is faster than {of} can turn, {:.0} rpm", self.max_rpm));
        let feed = past(toolpath.fastest_feed(), self.max_feed)
            .map(|feed| format!("a feed of {} is faster than {of} can cut, {}", both(feed), both(self.max_feed)));
        let said: Vec<String> = speed.into_iter().chain(feed).collect();
        (!said.is_empty()).then(|| format!("{}: check it before the program is run", said.join("; ")))
    }
}

/// The id of the machine a milling setup is on when it names none.
pub const GENERIC_MILL: &str = "generic_mill";
/// The id of the machine a turning setup is on when it names none (decision 0076 of the CAM work).
pub const GENERIC_LATHE: &str = "generic_lathe";
/// A generic lathe's top spindle speed, rev/min: what most small lathes' chucks are rated to.
pub const GENERIC_LATHE_MAX_RPM: f64 = 4_000.0;

/// The machines a setup can name: a generic mill (any machine, its speeds kept to what most
/// can run), the machines the work is tested on, and a generic lathe and the lathe the work is
/// tested on. The owner's Haas VF-4SS has the 12 000 rev/min spindle of the SS models (the owner,
/// 2026-11-24), and cuts at up to 833 in/min (Haas's page for the machine). The owner's ST-10's top
/// speed is Haas's standard 6000 rev/min (decision 0076: **to check with the owner**, with its chuck's
/// rating), and its feeds are kept to the generic 500 in/min until its own are known.
pub const BUILTIN_MACHINES: [Machine; 4] = [
    Machine { id: GENERIC_MILL, name: "", kind: MachineKind::Mill, max_rpm: GENERIC_MAX_RPM, max_feed: GENERIC_MAX_FEED },
    Machine { id: "haas_vf4ss", name: "Haas VF-4SS", kind: MachineKind::Mill, max_rpm: 12_000.0, max_feed: 833.0 * 25.4 },
    Machine { id: GENERIC_LATHE, name: "", kind: MachineKind::Lathe, max_rpm: GENERIC_LATHE_MAX_RPM, max_feed: GENERIC_MAX_FEED },
    Machine { id: "haas_st10", name: "Haas ST-10", kind: MachineKind::Lathe, max_rpm: 6_000.0, max_feed: GENERIC_MAX_FEED },
];

/// The machine a setup naming `id` is on: the generic mill when it names none; `None` for an id
/// this version does not know (a design from a later one, a script's typing slip).
pub fn machine(id: Option<&str>) -> Option<&'static Machine> {
    machine_of(id, MachineKind::Mill)
}

/// The machine a setup of `kind` naming `id` is on: the generic one of that kind when it names none.
pub fn machine_of(id: Option<&str>, kind: MachineKind) -> Option<&'static Machine> {
    let id = id.unwrap_or(match kind {
        MachineKind::Mill => GENERIC_MILL,
        MachineKind::Lathe => GENERIC_LATHE,
    });
    BUILTIN_MACHINES.iter().find(|machine| machine.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toolpath_faster_than_the_machine_cuts_is_warned_of() {
        use crate::{ArcDirection, DrillCycle, Move, Plane};
        use solidcraft_kernel_api::Vec3;
        let p = Vec3::default();
        let of = |moves: Vec<Move>| Toolpath { start: p, moves };
        let arc = |feed| Move::Arc { to: p, center: p, plane: Plane::Xy, direction: ArcDirection::Clockwise, feed };
        let drill = |feed| Move::Drill { to: p, r: 1.0, retract: 1.0, cycle: DrillCycle::Drill { dwell: 0.0 }, feed };
        let line = |feed| Move::Linear { to: p, feed };
        let cuts: [&dyn Fn(f64) -> Move; 3] = [&line, &arc, &drill];
        let haas = machine(Some("haas_vf4ss")).unwrap();
        let generic = machine(None).unwrap();
        // 833 in/min is 21 158.2 mm/min: at it nothing, past it a warning, whatever kind of move it is.
        assert!((haas.max_feed - 21_158.2).abs() < 1e-9);
        for cut in cuts {
            assert_eq!(haas.too_fast(&of(vec![cut(100.0), cut(21_158.2), cut(50.0)])), None);
            let why = haas.too_fast(&of(vec![cut(100.0), cut(1e6), cut(50.0)])).unwrap();
            assert!(why.contains("a feed of 1000000 mm/min (39370 in/min)"), "{why}");
            assert!(why.contains("the Haas VF-4SS can cut, 21158 mm/min (833 in/min)"), "{why}");
            assert!(haas.too_fast(&of(vec![cut(21_159.0)])).is_some());
        }
        // Slower than the Haas cuts, and faster than most mills.
        let at = of(vec![Move::Linear { to: p, feed: 15_000.0 }]);
        assert_eq!(haas.too_fast(&at), None);
        assert!(generic.too_fast(&at).is_some_and(|why| why.contains("most mills can cut, 12700 mm/min (500 in/min)")));
        // The spindle: at its top speed nothing, past it a warning, whichever change of it is faster,
        // and with a feed that is too fast as well, both in one.
        let turn = |rpm| Move::Spindle { rpm, direction: crate::SpindleDirection::Clockwise };
        assert_eq!(haas.too_fast(&of(vec![turn(12_000.0), line(100.0), turn(500.0)])), None);
        let why = haas.too_fast(&of(vec![turn(500.0), turn(15_000.0), line(100.0), turn(900.0)])).unwrap();
        assert_eq!(why, "a spindle speed of 15000 rpm is faster than the Haas VF-4SS can turn, 12000 rpm: check it before the program is run");
        let why = generic.too_fast(&of(vec![turn(12_000.0), line(15_000.0)])).unwrap();
        let (speed, feed) = why.split_once("; ").unwrap();
        assert_eq!(speed, "a spindle speed of 12000 rpm is faster than most mills can turn, 10000 rpm");
        assert!(feed.starts_with("a feed of 15000 mm/min") && feed.ends_with(": check it before the program is run"), "{why}");
        // Nothing that cuts: nothing to say.
        assert_eq!(haas.too_fast(&of(vec![Move::Rapid { to: p }, Move::Dwell { seconds: 1.0 }])), None);
        assert_eq!(haas.too_fast(&Toolpath::default()), None);
    }

    #[test]
    fn a_setup_is_on_the_generic_mill_unless_it_names_a_machine_this_version_knows() {
        assert_eq!(machine(None).map(|m| (m.id, m.max_rpm)), Some((GENERIC_MILL, 10_000.0)));
        assert_eq!(machine(Some("haas_vf4ss")).map(|m| (m.name, m.max_rpm)), Some(("Haas VF-4SS", 12_000.0)));
        assert_eq!(machine(Some("generic_mill")), machine(None));
        for unknown in ["", "haas", "HAAS_VF4SS", "a".repeat(10_000).as_str()] {
            assert!(machine(Some(unknown)).is_none(), "{unknown}");
        }
    }
}
