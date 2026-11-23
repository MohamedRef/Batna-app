//! Which lesson steps explain a book page (#831): the page sheet lists them
//! so a page leads to its explanation, and the lecture's book-order outline
//! uses the same list.

use crate::content::Library;
use dioxus::prelude::*;

use super::{Scope, in_scope};

/// One lesson step that cites a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Explain {
    pub lesson: String,
    pub title: String,
    /// 0-based step index.
    pub step: usize,
}

/// Every lesson step citing `page` in `scope`'s book, in book order
/// (lecture, then lesson, then step).
pub fn explains(lib: &Library, page: u32, scope: &Scope) -> Vec<Explain> {
    lib.all_lessons()
        .filter(|(lec, _)| in_scope(lib, scope, lec))
        .flat_map(|(_, l)| {
            l.steps.iter().enumerate().filter(|(_, s)| s.page == Some(page)).map(|(k, _)| Explain {
                lesson: l.id.clone(),
                title: l.title.clone(),
                step: k,
            })
        })
        .collect()
}

/// Keep the current attempt and the sheet mounted while reading a reference.
#[component]
pub(super) fn ExplanationList(entries: Vec<Explain>, held: bool) -> Element {
    let mut selected = use_signal(|| None::<usize>);
    rsx! {
        ul { class: "tap-list bk-explain-list",
            for (i, e) in entries.iter().enumerate() {
                li { key: "{e.lesson}#{e.step}",
                    button {
                        class: "tap tap-row bk-explain-row",
                        aria_expanded: selected() == Some(i),
                        aria_controls: "bk-step-{e.lesson}-{e.step}",
                        onclick: move |_| {
                            let next = (selected() != Some(i)).then_some(i);
                            selected.set(next);
                        },
                        span { class: "tap-row-main",
                            crate::learn::text::Line { text: e.title.clone() }
                            span { class: "muted small", {crate::i18n::learn::step_n(e.step + 1)} }
                        }
                        span { class: "bk-disclosure", aria_hidden: "true", "⌄" }
                    }
                    div { id: "bk-step-{e.lesson}-{e.step}", hidden: selected() != Some(i),
                        if selected() == Some(i) {
                            if held {
                                p { class: "bk-step-preview muted", {crate::i18n::book::EXPLANATION_HELD} }
                            } else if let Some(step) = Library::get().lesson(&e.lesson).and_then(|(_, l)| l.steps.get(e.step)) {
                                div { class: "bk-step-preview", crate::learn::StepPreview { step, of: e.lesson.clone() } }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cited_page_lists_its_steps_and_an_uncited_one_none() {
        let lib = Library::get();
        let (lec, l) = lib.all_lessons().find(|(lec, _)| lec.starts_with("hb.")).unwrap();
        let (k, page) = l.steps.iter().enumerate().find_map(|(k, s)| s.page.map(|p| (k, p))).unwrap();
        let scope = super::super::scope(lib, lec);
        let found = explains(lib, page, &scope);
        assert!(found.iter().any(|e| e.lesson == l.id && e.step == k), "{found:?}");
        assert!(found.iter().all(|e| e.lesson.starts_with("hb.")), "stays in the hepatology book");
        assert!(explains(lib, 99_999, &scope).is_empty());
    }
}
