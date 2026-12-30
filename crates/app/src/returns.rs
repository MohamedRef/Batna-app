//! "Back to where I was" (Mohamed, 2026-11-29): a link inside a lesson, a
//! review card, a question or a case («اشرحهولي», a book page, a lecture,
//! a calculator) leaves the spot he was on; the page it opens shows one bar
//! that goes straight back there, the lesson step or the card as he left it.
//!
//! The order of spots is `study_shell::ReturnTrail` and the bar is
//! `study_ui::ReturnBar`, shared with Steps and Kabar. This file says what a
//! spot is in Batna, how to read the current one and how to reopen it.
//!
//! Only spots with progress in them are kept: a lesson he is part-way
//! through, a review session, a question paper, an open case or a lecture
//! page. A jump from a list (Today, the lessons list) needs no way back
//! beyond the usual navigation.

use std::cell::Cell;

use dioxus::prelude::*;
use study_shell::ReturnTrail;

use crate::content::Library;
use crate::i18n::returns as tx;
use crate::{Screen, Ui};

/// A place a jump can come back to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spot {
    /// A lesson open in the player at this step (0-based), and the screen
    /// its × goes back to, which reopening it must not change.
    Lesson { id: String, step: usize, from: Screen },
    /// Lecture pages (the last one on top) open over a screen.
    Page { stack: Vec<String>, on: Screen },
    /// A case or a calc item open on the Cases screen.
    Case(crate::case::Spot),
    /// A screen holding a session in progress (Study, Bank).
    Screen(Screen),
}

static TRAIL: GlobalSignal<ReturnTrail<Spot>> = Signal::global(ReturnTrail::new);

thread_local! {
    /// Set while a return reopens its spot, so reopening is not a new jump.
    static RETURNING: Cell<bool> = const { Cell::new(false) };
}

/// The spot he is on now, if it is one worth coming back to.
pub fn here(ui: Ui) -> Option<Spot> {
    let screen = *ui.screen.peek();
    if let Some((stack, on)) = crate::lecture::spot(screen) {
        return Some(Spot::Page { stack, on });
    }
    match screen {
        Screen::Learn => {
            crate::learn::spot().map(|(id, step)| Spot::Lesson { id, step, from: crate::learn::from() })
        }
        Screen::Study if crate::study::in_session() => Some(Spot::Screen(Screen::Study)),
        Screen::Bank if crate::bank::in_paper() => Some(Spot::Screen(Screen::Bank)),
        Screen::Cases => crate::case::spot().map(Spot::Case),
        _ => None,
    }
}

/// Whether a spot on the trail still holds what he left: a review session
/// that has ended since (or a question paper handed in and closed) is not
/// offered, since going back would open a finished session.
fn alive(spot: &Spot) -> bool {
    match spot {
        Spot::Screen(Screen::Study) => crate::study::in_session(),
        Spot::Screen(Screen::Bank) => crate::bank::in_paper(),
        _ => true,
    }
}

/// The latest spot worth going back to; finished sessions are let go.
fn live_top() -> Option<Spot> {
    loop {
        let top = TRAIL.peek().top().cloned()?;
        if alive(&top) {
            return Some(top);
        }
        TRAIL.write().take();
    }
}

/// Call before a jump moves away: remembers where he is, when that is a
/// spot worth coming back to. Reopening a spot from the bar is not a jump.
pub fn leave(ui: Ui) {
    if RETURNING.get() {
        return;
    }
    let Some(spot) = here(ui) else { return };
    TRAIL.write().leave(spot);
}

/// Goes back to the latest spot; the one before it is offered next.
pub fn go_back(ui: Ui) {
    if live_top().is_none() {
        return;
    }
    let Some(spot) = TRAIL.write().take() else { return };
    RETURNING.set(true);
    reopen(ui, spot);
    RETURNING.set(false);
}

fn reopen(mut ui: Ui, spot: Spot) {
    crate::gopage::close();
    match spot {
        Spot::Lesson { id, step, from } => {
            crate::lecture::close_all();
            crate::learn::open_at(ui, &id, step);
            // Opening from the screen he jumped to would make × go there.
            crate::learn::set_from(from);
        }
        Spot::Page { stack, on } => {
            ui.screen.set(on);
            crate::lecture::reopen(stack, on);
        }
        Spot::Case(case) => {
            crate::lecture::close_all();
            crate::case::reopen(ui, case);
        }
        Spot::Screen(screen) => {
            crate::lecture::close_all();
            ui.screen.set(screen);
        }
    }
}

/// What the bar calls the spot.
fn place(spot: &Spot) -> String {
    let lib = Library::get();
    match spot {
        Spot::Lesson { id, step, .. } => match lib.lesson(id) {
            Some((_, l)) => format!("{} · {}", l.title, crate::i18n::learn::step_of(step + 1, l.steps.len())),
            None => id.clone(),
        },
        Spot::Page { stack, .. } => match stack.last().map(String::as_str) {
            Some(crate::lecture::REFERENCES) => tx::REFERENCES.to_string(),
            // A tool's page (notes, the course map…) by the name the nav shows.
            Some(id) => crate::more::page_label(id).unwrap_or_else(|| lib.title(id)).to_string(),
            None => String::new(),
        },
        Spot::Case(case) => crate::case::spot_title(case)
            .map_or_else(|| tx::CASE.to_string(), |t| format!("{} · {t}", tx::CASE)),
        Spot::Screen(Screen::Bank) => tx::BANK.to_string(),
        Spot::Screen(Screen::Study) => tx::STUDY.to_string(),
        Spot::Screen(screen) => screen.label().to_string(),
    }
}

/// The bar, first in the scrolling content. It shows while a spot waits,
/// and goes once he is back on it however he got there.
#[component]
pub fn ReturnBar() -> Element {
    let ui = use_context::<Ui>();
    // Re-read on every move: the screen, an open lesson's step, a page.
    let _ = ui.screen.read();
    let _ = crate::learn::spot_rev();
    let now = here(ui);
    let top = TRAIL.read().top().cloned().filter(alive);
    let stale = TRAIL.peek().top().is_some_and(|t| !alive(t));
    // A session that ended under the trail is let go, so the bar offers
    // the spot before it (or goes).
    use_effect(use_reactive!(|stale| {
        if stale {
            live_top();
        }
    }));
    let arrived = matches!((&top, &now), (Some(t), Some(n)) if t == n);
    use_effect(use_reactive!(|arrived| {
        if arrived {
            let now = here(ui);
            if let Some(now) = now {
                TRAIL.write().arrived(&now);
            }
        }
    }));
    let Some(spot) = top.filter(|_| !arrived) else {
        return rsx! {};
    };
    rsx! {
        style { {study_ui::RETURN_BAR_CSS} }
        study_ui::ReturnBar {
            label: tx::BACK,
            place: place(&spot),
            dismiss: tx::DISMISS,
            on_return: move |_| go_back(ui),
            on_dismiss: move |_| TRAIL.write().clear(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_spot_is_named_the_way_he_knows_it() {
        let lib = Library::get();
        let (lecture, lesson) = lib.all_lessons().next().expect("a lesson");
        let named = place(&Spot::Lesson { id: lesson.id.clone(), step: 0, from: Screen::Today });
        assert!(named.starts_with(lesson.title.as_str()), "{named}");
        assert!(named.ends_with(&crate::i18n::learn::step_of(1, lesson.steps.len())), "{named}");
        let page = Spot::Page { stack: vec![lecture.to_string()], on: Screen::Bank };
        assert_eq!(place(&page), lib.title(lecture));
        let refs = Spot::Page { stack: vec![crate::lecture::REFERENCES.into()], on: Screen::Today };
        assert_eq!(place(&refs), tx::REFERENCES);
        assert_eq!(place(&Spot::Screen(Screen::Study)), tx::STUDY);
        assert_eq!(place(&Spot::Screen(Screen::Bank)), tx::BANK);
        assert_eq!(place(&Spot::Screen(Screen::Oral)), Screen::Oral.label());
        assert_eq!(
            place(&Spot::Lesson { id: "nope.L1.x".into(), step: 0, from: Screen::Today }),
            "nope.L1.x"
        );
        // Tool pages by the name the nav gives them, never their raw id.
        for (id, label) in [
            (crate::notes::PAGE, crate::more::NOTES.label),
            (crate::examnight::PAGE, crate::more::EXAM_NIGHT.label),
            (crate::courses::MAP, crate::more::COURSES.label),
            (crate::abbrdict::PAGE, crate::more::ABBREVIATIONS.label),
        ] {
            let page = Spot::Page { stack: vec![id.into()], on: Screen::Study };
            assert_eq!(place(&page), label, "{id}");
        }
    }

    #[test]
    fn a_session_that_has_ended_is_not_offered() {
        fn app() -> Element {
            use_hook(|| {
                let page = Spot::Page { stack: vec![crate::notes::PAGE.into()], on: Screen::Today };
                TRAIL.write().leave(page.clone());
                // No review session runs now: the Study spot left earlier is stale.
                TRAIL.write().leave(Spot::Screen(Screen::Study));
                assert!(!alive(&Spot::Screen(Screen::Study)));
                assert_eq!(live_top(), Some(page), "the spot before it is offered");
                assert_eq!(TRAIL.peek().len(), 1);
                TRAIL.write().clear();
            });
            rsx! { "ok" }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
    }
}
