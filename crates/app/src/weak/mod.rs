//! Weak-fact marks: an item whose last answer was a miss (an MCQ answered
//! wrong, a card rated Again) marks its book page. A lesson step citing
//! that page shows a quiet «راجعها تاني» under it, and the page sheet lists
//! the facts to go over again. The next right answer clears the mark.
//!
//! Marks are computed from the review log, so they agree on every device
//! with nothing new to sync. Showing them is a synced setting
//! (`weak_marks`), on by default. Inspired by AMBOSS's underline that stays
//! until the concept is answered correctly.
//!
//! Adapted from Steps-app main: crates/app/src/weak/mod.rs. Batna's page
//! numbers count per course book (or per lecture for slides), so a page's
//! weak facts come from the page sheet's scope, never another book's page
//! with the same number.

use std::collections::{BTreeSet, HashMap};

use batna_core::content::Item;
use batna_core::review::{Grade, LoggedReview};
use batna_core::srs::Twins;
use dioxus::prelude::*;

use crate::content::Library;
use crate::i18n::weak as tx;
use crate::look::{Css, css};
use crate::pagesheet::Scope;

pub(crate) const CSS: Css = css!("src/weak/weak.css");
const KEY: &str = "weak_marks";

/// Items whose last logged answer was a miss. `log` comes oldest first.
/// Items linked by `same_as` share one schedule, so they share the mark
/// too: a miss on either marks both, a right answer to either clears both.
pub fn weak_ids<'a>(log: impl IntoIterator<Item = &'a LoggedReview>, twins: &'a Twins) -> BTreeSet<String> {
    let mut last = HashMap::new();
    for l in log {
        last.insert(twins.key(l.event.item_id.as_str()), l.event.grade == Grade::Again);
    }
    let mut weak = BTreeSet::new();
    for (key, _) in last.into_iter().filter(|&(_, missed)| missed) {
        match twins.members(key) {
            [] => {
                weak.insert(key.to_string());
            }
            members => weak.extend(members.iter().cloned()),
        }
    }
    weak
}

/// The weak items cited on page `page` of `scope`'s book, in book order.
pub fn on_page<'a>(lib: &'a Library, weak: &BTreeSet<String>, scope: &Scope, page: u32) -> Vec<&'a Item> {
    lib.index
        .lectures
        .iter()
        .filter(|e| crate::pagesheet::in_scope(lib, scope, &e.id))
        .filter_map(|e| lib.lectures.get(&e.id))
        .flat_map(|l| l.items.iter())
        .filter(|i| i.src.page == page && weak.contains(&i.id))
        .collect()
}

fn load() -> bool {
    crate::store::shared().setting(KEY).unwrap_or(true)
}

/// Whether the marks show.
pub static SHOW: GlobalSignal<bool> = Signal::global(load);

pub fn set_show(on: bool) {
    crate::store::save_setting(KEY, &on);
    *SHOW.write() = on;
}

/// After a sync or restore.
pub fn reload() {
    let fresh = load();
    if *SHOW.peek() != fresh {
        *SHOW.write() = fresh;
    }
}

/// The weak set, when the review state is in context and the marks show.
/// Subscribes the caller to answers.
pub fn use_weak() -> Option<BTreeSet<String>> {
    let review = try_use_context::<crate::store::Review>()?;
    let _ = (review.revision)();
    if !SHOW() {
        return None;
    }
    Some(review.backend.borrow().weak())
}

/// Under a lesson step: a quiet mark when a fact from its page was missed.
/// A tap opens the page's sheet, which lists those facts.
#[component]
pub fn StepMark(of: String, page: u32) -> Element {
    let Some(weak) = use_weak() else {
        return rsx! {};
    };
    let lib = Library::get();
    let scope = crate::pagesheet::scope(lib, &of);
    if on_page(lib, &weak, &scope, page).is_empty() {
        return rsx! {};
    }
    let slide = matches!(scope, Scope::Slides(_));
    rsx! {
        style { {CSS.text()} }
        button {
            class: "weak-mark",
            title: if slide { tx::WHY_SLIDE } else { tx::WHY },
            onclick: move |_| crate::pagesheet::open(page, &of, None, false, None),
            {tx::MARK}
        }
    }
}

/// Settings › Study: show or hide the marks.
#[component]
pub fn WeakSection() -> Element {
    let on = SHOW();
    rsx! {
        style { {CSS.text()} }
        crate::ui::Card {
            h2 { {tx::SETTING_TITLE} }
            label { class: "weak-toggle",
                input { r#type: "checkbox", checked: on, onchange: move |e| set_show(e.checked()) }
                span { {tx::SETTING_LINE} }
            }
        }
    }
}

#[cfg(test)]
mod tests;
