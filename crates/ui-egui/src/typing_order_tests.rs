use egui::{Event, Key, Modifiers};

use super::TypingOrder;

fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }
}

fn tab() -> Event {
    key(Key::Tab, true, Modifiers::NONE)
}

/// What each frame takes of `events`, all of which come with the first, until none is left.
fn frames(events: Vec<Event>) -> Vec<Vec<Event>> {
    let (mut order, mut waiting, mut taken) = (TypingOrder::default(), events, Vec::new());
    while !waiting.is_empty() {
        assert!(taken.len() < 100, "an event waits for ever: {waiting:?}");
        let later = order.later(&mut waiting);
        taken.push(std::mem::replace(&mut waiting, later));
    }
    taken
}

#[test]
fn a_tab_waits_for_what_was_typed_before_it_and_what_is_typed_next_waits_for_the_field() {
    let text = |text: &str| Event::Text(text.into());
    let back = key(Key::Tab, true, Modifiers::SHIFT);
    for tab in [tab(), back] {
        let events = vec![text("5"), text("0"), tab.clone(), text("6"), tab.clone()];
        let taken = frames(events);
        assert_eq!(taken, vec![vec![text("5"), text("0")], vec![tab.clone()], vec![], vec![], vec![text("6")], vec![tab]]);
    }
    // Each of several Tabs moves the focus once, in the frame after the one before it; what is
    // typed next waits for the last of them.
    assert_eq!(frames(vec![tab(), tab()]), vec![vec![tab()], vec![tab()]]);
    let after_two = vec![tab(), tab(), text("5")];
    assert_eq!(frames(after_two), vec![vec![tab()], vec![tab()], vec![], vec![], vec![text("5")]]);
    // Other kinds of typing wait as well: a key on its own, and what is pasted or composed.
    let backspace = key(Key::Backspace, true, Modifiers::NONE);
    for typed in [backspace, Event::Paste("7".into()), Event::Copy, Event::Cut, Event::Ime(egui::ImeEvent::Commit("7".into()))] {
        assert_eq!(frames(vec![typed.clone(), tab()]), vec![vec![typed.clone()], vec![tab()]]);
        assert_eq!(frames(vec![tab(), typed.clone()]), vec![vec![tab()], vec![], vec![], vec![typed]]);
    }
}

#[test]
fn nothing_waits_that_needs_no_order_and_every_event_is_taken_once_in_order() {
    let text = Event::Text("5".into());
    let click = |pressed| Event::PointerButton { pos: egui::Pos2::ZERO, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    // Typing without a Tab, a Tab with the releases of keys, Ctrl+Tab (which moves no focus), and
    // the pointer: one frame takes each of them whole.
    let released = key(Key::Num5, false, Modifiers::NONE);
    let ctrl_tab = key(Key::Tab, true, Modifiers::COMMAND);
    for events in [
        vec![key(Key::Num5, true, Modifiers::NONE), text.clone(), released.clone(), text.clone()],
        vec![released.clone(), tab(), key(Key::Tab, false, Modifiers::NONE), released],
        vec![text.clone(), ctrl_tab, text.clone()],
        vec![click(true), click(false), tab(), Event::PointerMoved(egui::Pos2::ZERO)],
    ] {
        assert_eq!(frames(events.clone()), vec![events]);
    }
    // A later frame's typing waits no longer than it has to, and then does not wait at all.
    let mut order = TypingOrder::default();
    assert!(order.later(&mut vec![tab()]).is_empty());
    for waits in [true, true, false, false] {
        assert_eq!(!order.later(&mut vec![text.clone()]).is_empty(), waits);
    }
    // Every event of a long run is taken once, in the order it came in.
    let run: Vec<Event> = (0..40)
        .map(|k| match k % 7 {
            2 | 5 => tab(),
            3 => click(k % 2 == 0),
            _ => Event::Text(k.to_string()),
        })
        .collect();
    assert_eq!(frames(run.clone()).concat(), run);
}
