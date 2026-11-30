//! What is typed and the Tabs between, kept in order when one frame takes several keys.
//!
//! A slow frame takes every key pressed while the one before it was drawn. egui 0.37 moves the
//! focus for a Tab as a frame begins, before any field reads the frame's typing, and moves it
//! once however many Tabs there are. So a number typed and the Tab after it, in one frame, put
//! the number in the next field; and as a field selects its text in the frames after it gets the
//! focus, what is typed there at once goes on the end of the number it had.
//!
//! [`TypingOrder::later`] leaves in a frame what it can take in order and gives back the rest,
//! which waits with a click that comes after typing (`SolveApp::hold_click_after_typing`).
use egui::{Event, Key};

/// How many frames after a Tab's take nothing typed. Shift+Tab moves the focus a frame later
/// than Tab, and the field that gets it has to select its text before it is typed in.
const SETTLE: u8 = 2;

#[derive(Default)]
pub(crate) struct TypingOrder {
    /// How many frames are still to pass before one takes what is typed after a Tab.
    settling: u8,
}

impl TypingOrder {
    /// Leaves in `events` what this frame can take in order, and gives back the rest for the
    /// frames after it: typing up to a Tab, or one Tab and nothing typed after it. A Tab that
    /// comes first in a frame never waits: only what is typed needs the field to be ready.
    pub(crate) fn later(&mut self, events: &mut Vec<Event>) -> Vec<Event> {
        let (mut typed, mut tabbed, settling) = (false, false, self.settling > 0);
        self.settling = self.settling.saturating_sub(1);
        for (at, event) in events.iter().enumerate() {
            let tab = moves_focus(event);
            if (tab && (typed || tabbed)) || (typing(event) && (tabbed || settling)) {
                return events.split_off(at);
            }
            if tab {
                (tabbed, self.settling) = (true, SETTLE);
            }
            typed |= typing(event);
        }
        Vec::new()
    }
}

/// Whether egui moves the focus for `event`: Tab or Shift+Tab, and no other key with it.
fn moves_focus(event: &Event) -> bool {
    matches!(event, Event::Key { key: Key::Tab, pressed: true, modifiers, .. } if !modifiers.any() || modifiers.shift_only())
}

/// Whether a field would read `event`. The release of a key changes no text.
fn typing(event: &Event) -> bool {
    match event {
        Event::Key { pressed, .. } => *pressed && !moves_focus(event),
        Event::Text(_) | Event::Paste(_) | Event::Copy | Event::Cut | Event::Ime(_) => true,
        _ => false,
    }
}

#[cfg(test)]
#[path = "typing_order_tests.rs"]
mod tests;
