//! A new paper asked for while another is on hand (a search result, a retest
//! of mistakes, the planner's lesson quiz, the setup's Start). Starting it
//! would close the one he is part-way through, so the bank asks first: keep
//! going, or start the new one. Nothing happens until he picks.

use batna_core::exam::{Mode, Question};
use dioxus::prelude::*;

use super::{PAUSED, PHASE, Phase, leave, resume, start_now};
use crate::i18n::bank as tx;

/// The paper waiting for his answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Next {
    pub mode: Mode,
    pub questions: Vec<Question>,
}

pub static WAITING: GlobalSignal<Option<Next>> = Signal::global(|| None);

/// A paper he would lose his place in: one left or on screen that he has
/// answered or moved in. A paper not yet touched is replaced without asking.
pub(super) fn busy() -> bool {
    PAUSED.peek().as_ref().is_some_and(touched) || matches!(&*PHASE.peek(), Phase::Running(p) if touched(p))
}

/// Answered, drafted or moved in: there is a place to lose.
pub(super) fn touched(p: &super::Paper) -> bool {
    p.at > 0 || p.draft.is_some() || p.answers.iter().any(|a| a.chosen.is_some())
}

/// The paper on hand ended (submitted, or a tutor set left): nothing is
/// left to keep, so a waiting question goes instead of asking about nothing.
pub(super) fn settle() {
    if WAITING.peek().is_some() && !busy() {
        *WAITING.write() = None;
    }
}

/// Whether the paper on hand is a timed one (it gets scored as it stands).
fn on_hand_timed() -> bool {
    PAUSED.peek().is_some() || matches!(&*PHASE.peek(), Phase::Running(p) if p.mode.timed())
}

/// Keep the paper on hand: the left one comes back on screen.
fn keep() {
    *WAITING.write() = None;
    if PAUSED.peek().is_some() && matches!(*PHASE.peek(), Phase::Setup) {
        resume();
    }
}

/// Start the new paper: the running one is left first, so a timed paper is
/// scored as it stands and a tutor set (already in review) just ends.
fn replace() {
    let Some(next) = WAITING.write().take() else { return };
    if matches!(*PHASE.peek(), Phase::Running(_)) {
        leave();
    }
    start_now(next.mode, next.questions);
}

#[component]
pub fn Waiting() -> Element {
    let Some(next) = WAITING.read().clone() else { return rsx! {} };
    let body = if on_hand_timed() { tx::WAITING_TIMED } else { tx::WAITING_TUTOR };
    let n = next.questions.len();
    rsx! {
        crate::ui::Card { class: "bank-waiting", role: "alertdialog", aria_label: tx::WAITING_TITLE,
            p { strong { {tx::WAITING_TITLE} } }
            p { class: "muted small", {body} }
            div { class: "start-row",
                button { class: "btn btn-primary bank-waiting-keep", "data-back": "true", onclick: move |_| keep(), {tx::WAITING_KEEP} }
                button { class: "btn btn-secondary bank-waiting-new", onclick: move |_| replace(),
                    {tx::WAITING_NEW}
                    " ({crate::i18n::count::count(n, &crate::i18n::count::QUESTION)})"
                }
            }
        }
    }
}
