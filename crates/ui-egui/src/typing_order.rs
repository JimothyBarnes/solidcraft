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
//!
//! The app's hook is not run once a frame. While its window is not drawn (it is covered, its
//! redraw is late, or a control request is answered before it) eframe runs the app's logic
//! alone: no pass takes the input, and the hook gets it again in front of what has come since.
//! What waits goes after that ([`TypingOrder::not_taken`]), and only passes count
//! ([`TypingOrder::pass`]).
use egui::{Event, Key};

/// How many passes after a Tab's take nothing typed. Shift+Tab moves the focus a frame later
/// than Tab, and the field that gets it has to select its text before it is typed in.
const SETTLE: u8 = 2;

#[derive(Default)]
pub(crate) struct TypingOrder {
    /// Whether a pass has taken what the hook last left, which is `left` events.
    passed: bool,
    left: usize,
    /// Whether there is a Tab among them.
    left_tab: bool,
    /// How many passes are still to come before one takes what is typed after a Tab.
    settling: u8,
}

impl TypingOrder {
    /// A pass takes the input: the window's UI is run.
    pub(crate) fn pass(&mut self) {
        self.passed = true;
    }

    /// How many of `events` the hook left before and no pass has taken: they come first.
    pub(crate) fn not_taken(&self, events: &[Event]) -> usize {
        if self.passed { 0 } else { self.left.min(events.len()) }
    }

    /// Leaves in `events` what the next pass can take in order, and gives back the rest for the
    /// ones after it: typing up to a Tab, or one Tab and nothing typed after it. A Tab that
    /// comes first never waits: only what is typed needs the field to be ready.
    pub(crate) fn later(&mut self, events: &mut Vec<Event>) -> Vec<Event> {
        if std::mem::take(&mut self.passed) {
            self.settling = if self.left_tab { SETTLE } else { self.settling.saturating_sub(1) };
        }
        let (mut typed, mut tabbed) = (false, false);
        let mut take = events.len();
        for (at, event) in events.iter().enumerate() {
            let tab = moves_focus(event);
            if (tab && (typed || tabbed)) || (typing(event) && (tabbed || self.settling > 0)) {
                take = at;
                break;
            }
            tabbed |= tab;
            typed |= typing(event);
        }
        (self.left, self.left_tab) = (take, tabbed);
        events.split_off(take)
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
