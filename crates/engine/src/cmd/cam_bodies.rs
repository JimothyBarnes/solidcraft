//! The bodies a setup machines, by name (decision 0055 of the CAM work): the ones there are to
//! choose from, what to check of a setup that lists none, and the lists kept as a body is renamed.
//!
//! A setup that lists its bodies machines those, shown or hidden. One that lists none machines
//! every body that is shown, so that hiding or showing one can move its zero and change its program.
use solidcraft_cam::Setup;

use super::manufacture::{load, store};
use crate::{Result, Session};

/// The most bodies a note names.
const MOST_NAMED: usize = 8;

/// A body of the design that a setup can machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupBody {
    pub name: String,
    pub shown: bool,
}

/// The design's bodies, as a setup can list them. It reads the design and changes nothing.
pub fn manufacture_bodies(s: &Session) -> Vec<SetupBody> {
    let Ok(st) = s.world_state() else { return Vec::new() };
    st.bodies.iter().map(|b| SetupBody { name: b.name.clone(), shown: s.body_visible(&b.name) }).collect()
}

/// What to check of the setup `id` about the bodies it machines, if anything.
pub fn manufacture_bodies_note(s: &Session, id: &str) -> Option<String> {
    let data = load(s, "cam.data").ok()?;
    note(s, data.setups.iter().find(|setup| setup.id == id)?)
}

/// What to check where `setup` lists no bodies and the design has more than one: which ones it
/// machines now. Every place that shows what a setup makes says it, once for the setup.
pub(super) fn note(s: &Session, setup: &Setup) -> Option<String> {
    if !setup.model_bodies.is_empty() {
        return None;
    }
    let bodies = manufacture_bodies(s);
    let shown: Vec<&str> = bodies.iter().filter(|body| body.shown).map(|body| body.name.as_str()).collect();
    // With none shown there is nothing to machine, and that is refused.
    if bodies.len() < 2 || shown.is_empty() {
        return None;
    }
    let mut names = shown.iter().take(MOST_NAMED).copied().collect::<Vec<_>>().join(", ");
    if shown.len() > MOST_NAMED {
        names += &format!(" and {} more", shown.len() - MOST_NAMED);
    }
    Some(format!(
        "setup '{}' machines every body that is shown ({names}): hiding or showing one can move its zero and change its program; choose its bodies in the setup",
        setup.name
    ))
}

/// Puts the new name of a body renamed from `old` to `new` in every setup's lists, also where one
/// lists a placed copy of it (`Old (K:2)`). It is part of the command that renames the body, so
/// that one undo puts all of it back, and goes before the session remembers the rename, which it
/// does by the design as it then is. Nothing is written where no setup lists the body, and data
/// that can't be read is left as it is: neither keeps a body from being renamed.
pub(super) fn renamed(s: &mut Session, cmd: &str, old: &str, new: &str) -> Result<()> {
    let Ok(mut data) = load(s, cmd) else { return Ok(()) };
    let mut changed = false;
    for setup in &mut data.setups {
        for name in setup.model_bodies.iter_mut().chain(&mut setup.fixture_bodies) {
            let copy = name.strip_prefix(old).filter(|rest| rest.is_empty() || s.own_body_name(name).as_deref() == Some(old));
            if let Some(renamed) = copy.map(|rest| format!("{new}{rest}")) {
                (*name, changed) = (renamed, true);
            }
        }
    }
    if changed { store(s, cmd, &data) } else { Ok(()) }
}
