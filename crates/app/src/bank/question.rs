//! One MCQ on screen: stem, options, and (once revealed) the explanation,
//! UWorld style: the right answer and why, why each other option is wrong,
//! the educational objective, the book page, the cards behind a miss and any
//! guideline update. The why lines and the objective are `study_ui`'s.

use batna_core::content::Body;
use batna_core::exam::Question;
use batna_core::review::verify::Check;
use dioxus::prelude::*;

use super::{lookup, topic_title};
use crate::i18n::bank as tx;
use crate::store::use_review;

#[component]
pub fn QuestionView(
    q: Question,
    chosen: Option<usize>,
    reveal: bool,
    /// Called with the original option index; `None` makes the options read-only.
    onchoose: Option<EventHandler<usize>>,
) -> Element {
    let Some((lecture, item)) = lookup(&q.id) else {
        return rsx! { p { class: "note", {tx::NOT_FOUND} } };
    };
    let Body::Mcq { stem, options, why, explanation, objective, .. } = &item.body else {
        return rsx! { p { class: "note", {tx::NOT_FOUND} } };
    };
    let topic = item.topic.as_deref().map(|t| topic_title(&lecture.lecture, t));
    let ui = use_context::<crate::Ui>();
    let rows = q.order.iter().enumerate().filter_map(|(shown, &orig)| {
        let text = options.get(orig)?.clone();
        let reason = why.get(orig).cloned().unwrap_or_default();
        let letter = char::from(b'A' + shown as u8);
        let state = answer_state(reveal, orig == q.answer, chosen == Some(orig));
        Some((orig, letter, text, reason, state))
    });
    let rows: Vec<_> = rows.collect();
    let locked = onchoose.is_none();
    let quote = item.src.quote.clone();
    let primary = rsx! {
        crate::ui::Card { element: crate::ui::CardElement::Article, class: "q",
            // Once the answer shows, the lecture chip opens the lecture's
            // page. While a paper runs it stays a label, so a stray tap never
            // leaves the paper.
            div { class: "q-meta", "data-study-extra": "true",
                if reveal {
                    button {
                        class: "chip tap",
                        title: tx::OPEN_LECTURE,
                        onclick: { let id = lecture.lecture.clone(); move |_| crate::lecture::open(ui, &id) },
                        bdi { "{crate::content::Library::get().crumb(&lecture.lecture)}" }
                    }
                } else {
                    span { class: "chip", bdi { "{crate::content::Library::get().crumb(&lecture.lecture)}" } }
                }
                if let Some(t) = topic {
                    span { class: "chip", bdi { "{t}" } }
                }
            }
            crate::learn::ItemPicture { item: item.clone(), answered: reveal }
            p { class: "q-stem", lang: "en", dir: "ltr", crate::labs::LabText { text: stem.to_string() } }
            ol { class: "q-options", lang: "en", dir: "ltr",
                for (orig, letter, text, reason, state) in rows.clone() {
                    li { key: "{orig}",
                        button {
                            class: "q-option answer",
                            "data-state": state,
                            disabled: locked,
                            "aria-pressed": if chosen == Some(orig) { "true" } else { "false" },
                            "aria-keyshortcuts": if locked { "" } else { letter.to_string() },
                            "data-peek": if reveal { reason.clone() } else { String::new() },
                            onclick: move |_| {
                                if let Some(h) = onchoose {
                                    h.call(orig);
                                }
                            },
                            span { class: "answer-key", "{letter}" }
                            span { class: "q-text answer-text", "{text}" }
                            // The state in words, so it never rests on colour alone.
                            if reveal && state == "correct" {
                                span { class: "answer-mark", lang: "ar", dir: "rtl", "✓ {tx::RIGHT_PICKED}" }
                            }
                            if reveal && state == "missed" {
                                span { class: "answer-mark", lang: "ar", dir: "rtl", "✓ {tx::RIGHT_ANSWER}" }
                            }
                            if reveal && state == "wrong" {
                                span { class: "answer-mark", lang: "ar", dir: "rtl", "✗ {tx::YOUR_ANSWER}" }
                            }
                        }
                        // Under each option on phones; the side pane has them on wide windows.
                        if reveal && !reason.is_empty() {
                            p { class: "q-why", "{reason}" }
                        }
                    }
                }
            }
        }
    };
    if !reveal {
        return primary;
    }
    // The explanation, UWorld style: why for every option with the right
    // answer ✓ and his wrong pick ✗ (wide windows; phones show each under
    // its option), the educational objective, the book page, the cards
    // behind a miss, the ✓ / ✎ / ✗ check and any guideline update.
    let lines: Vec<study_ui::WhyLine> = rows
        .iter()
        .map(|(_, letter, _, reason, state)| study_ui::WhyLine {
            key: letter.to_string(),
            mark: why_mark(state),
            text: reason.clone(),
        })
        .collect();
    let objective = objective.clone().unwrap_or_default();
    let blocks = explain_blocks(explanation);
    let secondary = rsx! {
        crate::ui::Card { element: crate::ui::CardElement::Div, class: "q-explain",
            h2 { class: "q-explain-head", {tx::EXPLANATION} }
            study_ui::Explanation { blocks, class: "q-explain-text" }
            study_ui::WhyList { lines, right: tx::RIGHT, wrong: tx::YOUR_ANSWER, class: "q-why-list" }
            study_ui::Objective { heading: tx::OBJECTIVE, text: objective, class: "q-objective" }
            div { class: "q-foot", "data-study-extra": "true",
                crate::hover::BookPage { page: item.src.page, quote, of: item.id.clone() }
                crate::notes::NoteChip {
                    anchor: batna_core::note::Anchor::Item(item.id.clone()),
                    page: (item.src.page > 0).then_some(item.src.page),
                }
            }
            // A miss shows the cards that hold what it tested.
            // On a phone in focus these step aside too (data-study-extra).
            div { class: "focus-extra", "data-study-extra": "true",
                if chosen != Some(q.answer) {
                    super::behind::Behind { lecture: lecture.lecture.clone(), item: item.clone() }
                }
                Report { item_id: q.id.clone() }
            }
            if let Some(u) = &item.update {
                aside { class: "q-update",
                    strong { {tx::UPDATE} }
                    p { lang: "en", dir: "ltr", "{u.text}" }
                    p { class: "muted small", bdi { "{u.reference}" } " · " {tx::UPDATE_NOTE} }
                }
            }
        }
    };
    rsx! {
        crate::desk::Panes { primary, secondary: Some(secondary) }
    }
}

/// An option's line in the explanation, from its `button.answer` state.
fn why_mark(state: &str) -> study_ui::WhyMark {
    match state {
        "correct" | "missed" => study_ui::WhyMark::Right,
        "wrong" => study_ui::WhyMark::Picked,
        _ => study_ui::WhyMark::Other,
    }
}

/// The shared `button.answer` state (docs/DESIGN.md): a draft is
/// "selected"; once revealed the right option is "correct" when he picked
/// it and "missed" when he didn't, and his wrong pick is "wrong".
fn answer_state(reveal: bool, right: bool, picked: bool) -> &'static str {
    match (reveal, right, picked) {
        (true, true, true) => "correct",
        (true, true, false) => "missed",
        (true, false, true) => "wrong",
        (false, _, true) => "selected",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::{answer_state, why_mark};

    #[test]
    fn answer_states_follow_the_shared_part() {
        assert_eq!(answer_state(false, true, true), "selected");
        assert_eq!(answer_state(false, false, false), "");
        assert_eq!(answer_state(true, true, true), "correct");
        assert_eq!(answer_state(true, true, false), "missed");
        assert_eq!(answer_state(true, false, true), "wrong");
        assert_eq!(answer_state(true, false, false), "");
    }

    #[test]
    fn the_right_answer_and_a_wrong_pick_get_their_marks() {
        use study_ui::WhyMark;
        assert_eq!(why_mark("correct"), WhyMark::Right);
        assert_eq!(why_mark("missed"), WhyMark::Right);
        assert_eq!(why_mark("wrong"), WhyMark::Picked);
        assert_eq!(why_mark(""), WhyMark::Other);
    }
}

/// ✓ / ✎ / ✗ the first time he sees the question (the review store's verify
/// bar), and afterwards a "report a problem" link that reopens that check.
#[component]
fn Report(item_id: String) -> Element {
    let review = use_review();
    let mut reopened = use_signal(|| false);
    let check = review.backend.borrow().check(&item_id);
    if check == Check::Ask || reopened() {
        return rsx! { crate::verify::VerifyBar { item_id } };
    }
    if check == Check::Hidden {
        return rsx! {};
    }
    rsx! {
        button {
            class: "btn-link small report",
            onclick: move |_| {
                review.backend.borrow_mut().undo_judgement(&item_id);
                reopened.set(true);
            },
            {tx::REPORT}
        }
    }
}

/// The item's teaching explanation as `study_ui` blocks.
pub(crate) fn explain_blocks(explanation: &[batna_core::content::Explain]) -> Vec<study_ui::ExplainBlock> {
    use batna_core::content::Explain;
    explanation
        .iter()
        .map(|b| match b {
            Explain::Para(p) => study_ui::ExplainBlock::Para(p.clone()),
            Explain::Table(batna_core::content::TableBlock { table }) => {
                study_ui::ExplainBlock::Table { columns: table.columns.clone(), rows: table.rows.clone() }
            }
        })
        .collect()
}
