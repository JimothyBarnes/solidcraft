use egui::{Event, Key, Modifiers};

use super::TypingOrder;

fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }
}

fn tab() -> Event {
    key(Key::Tab, true, Modifiers::NONE)
}

/// What each pass takes of `events`, all of which come before the first, until none is left.
fn frames(events: Vec<Event>) -> Vec<Vec<Event>> {
    let (mut order, mut waiting, mut taken) = (TypingOrder::default(), events, Vec::new());
    while !waiting.is_empty() {
        assert!(taken.len() < 100, "an event waits for ever: {waiting:?}");
        let later = order.later(&mut waiting);
        taken.push(std::mem::replace(&mut waiting, later));
        order.pass();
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
    // A later pass's typing waits no longer than it has to, and then does not wait at all. Runs of
    // the hook with no pass between them count for nothing.
    let mut order = TypingOrder::default();
    assert!(order.later(&mut vec![tab()]).is_empty());
    for waits in [true, true, false, false] {
        order.pass();
        for _ in 0..4 {
            assert_eq!(!order.later(&mut vec![text.clone()]).is_empty(), waits);
        }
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

#[test]
fn every_event_is_taken_once_in_order_however_often_the_hook_runs_between_passes() {
    // As eframe and the app do it: what no pass has taken comes back to the hook first, what waits
    // goes after that, and what is new after both.
    for seed in 1..400_u32 {
        let mut state = seed.wrapping_mul(2_654_435_761);
        let mut next = |n: u32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 16) % n
        };
        let (mut order, mut pending, mut waits) = (TypingOrder::default(), Vec::new(), Vec::new());
        let (mut sent, mut taken): (Vec<Event>, Vec<Vec<Event>>) = (Vec::new(), Vec::new());
        for run in 0..700 {
            // After the first half nothing new comes, and all that waits is taken.
            for k in 0..if run < 60 { next(4) } else { 0 } {
                let event = match next(5) {
                    0 => tab(),
                    1 => key(Key::Tab, true, Modifiers::SHIFT),
                    2 => key(Key::Tab, false, Modifiers::NONE),
                    _ => Event::Text(format!("{run}.{k}")),
                };
                sent.push(event.clone());
                pending.push(event);
            }
            let at = order.not_taken(&pending);
            pending.splice(at..at, std::mem::take(&mut waits));
            waits = order.later(&mut pending);
            if run >= 60 || next(3) == 0 {
                taken.push(std::mem::take(&mut pending));
                order.pass();
            }
        }
        assert!(pending.is_empty() && waits.is_empty(), "seed {seed}: {pending:?} {waits:?}");
        assert_eq!(taken.concat(), sent, "seed {seed}");
        // Each pass has typing or one Tab, not both, and the two after a Tab's have no typing.
        let tabs = |events: &[Event]| events.iter().filter(|e| super::moves_focus(e)).count();
        let typed = |events: &[Event]| events.iter().any(super::typing);
        for (at, events) in taken.iter().enumerate() {
            assert!(tabs(events) <= 1 && !(tabs(events) == 1 && typed(events)), "seed {seed}, pass {at}: {events:?}");
            let after = taken[at.saturating_sub(2)..at].iter().any(|before| tabs(before) > 0);
            assert!(!(after && typed(events)), "seed {seed}, pass {at}: {events:?}");
        }
    }
}
