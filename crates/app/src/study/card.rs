//! A recall card: read the question, answer in your head, reveal, grade.

use batna_core::content::{Body, Item};
use batna_core::review::Grade;
use dioxus::prelude::*;

use super::grade::GradeRow;
use crate::i18n::study as tx;

#[component]
pub fn CardItem(item: Item, on_grade: EventHandler<Grade>) -> Element {
    let Body::Card { front, back } = &item.body else { return rsx! {} };
    let reopened = try_use_context::<super::item::Reopened>().is_some_and(|r| r.0);
    let mut shown = use_signal(|| reopened);
    // Tablet and Mac: the question on one side, the answer in the wide column;
    // grading sits under both.
    rsx! {
        crate::desk::Panes {
            wide_side: shown(),
            primary: rsx! {
                crate::learn::ItemPicture { item: item.clone(), answered: shown() }
                p { class: "st-prompt", lang: "en", dir: "ltr", crate::labs::LabText { text: front.to_string() } }
                if !shown() {
                    p { class: "muted small", "data-study-extra": "true", {tx::THINK_FIRST} }
                    button {
                        class: "btn btn-primary btn-lg",
                        autofocus: true,
                        "aria-keyshortcuts": "Space",
                        onclick: move |_| shown.set(true),
                        {tx::REVEAL}
                    }
                }
            },
            secondary: shown().then(|| rsx! {
                div { class: "st-answer", lang: "en", dir: "ltr", crate::labs::LabText { text: back.to_string() } }
            }),
            footer: shown().then(|| rsx! {
                GradeRow { item_id: item.id.clone(), suggested: None, on_grade }
            }),
        }
    }
}
