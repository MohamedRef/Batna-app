//! "اللي ورا الغلطة": after a missed MCQ, the cards and clozes that hold the
//! facts it tested, and one tap to study them now. Its own topic on its own
//! book page first, then the rest of its topic; another topic on the same
//! page only for a question filed under no topic (a page holds several
//! topics, and their facts are not what it tested); never another lecture.
//! Answers in that session are ordinary reviews, so FSRS sees them like any
//! other. The paper stays where it was: the bank keeps it until he comes
//! back. Adapted from steps-app main: crates/app/src/bank/behind.rs.

use batna_core::content::{Item, Lecture};
use batna_core::review::StudyStore;
use dioxus::prelude::*;

use crate::i18n::bank as tx;
use crate::store::use_review;

/// At most this many facts under one question.
pub const MAX: usize = 4;

/// The facts behind `mcq` in its lecture, in book order within each rank:
/// playable items of its topic on its page, then the rest of its topic;
/// items of the same page under another topic only when the MCQ has no
/// topic. Never the MCQ itself, never hidden ones.
pub fn facts<'a>(lecture: &'a Lecture, mcq: &Item, hidden: impl Fn(&str) -> bool) -> Vec<&'a Item> {
    let page = (mcq.src.page > 0).then_some(mcq.src.page);
    let on_page = |i: &Item| page == Some(i.src.page);
    let in_topic = |i: &Item| mcq.topic.is_some() && i.topic == mcq.topic;
    // 0: same topic and page; 1: same topic; 2: same page, for an MCQ with no topic.
    let rank = |i: &Item| match (in_topic(i), on_page(i)) {
        (true, true) => Some(0),
        (true, false) => Some(1),
        (false, true) if mcq.topic.is_none() => Some(2),
        _ => None,
    };
    let mut found: Vec<(u8, &Item)> = lecture
        .items
        .iter()
        .filter(|i| i.id != mcq.id && crate::study::PLAYABLE.contains(&i.body.kind()) && !hidden(&i.id))
        .filter_map(|i| rank(i).map(|r| (r, i)))
        .collect();
    // Stable: book order stays within a rank.
    found.sort_by_key(|(r, _)| *r);
    found.into_iter().map(|(_, i)| i).take(MAX).collect()
}

/// Where a fact stands in review, in words.
fn state(store: &dyn StudyStore, id: &str, due: &[String]) -> &'static str {
    if store.is_new(id) {
        tx::FACT_NEW
    } else if due.iter().any(|d| d == id) {
        tx::FACT_DUE
    } else {
        tx::FACT_LEARNED
    }
}

/// The panel under a missed question's explanation; nothing when no card
/// holds its facts yet.
#[component]
pub fn Behind(lecture: String, item: Item) -> Element {
    let ui = use_context::<crate::Ui>();
    let review = use_review();
    let Some(lec) = crate::content::Library::get().lectures.get(&lecture) else {
        return rsx! {};
    };
    let rows: Vec<(String, String, &'static str)> = {
        let b = review.backend.borrow();
        let due = b.due(crate::store::now_ms());
        facts(lec, &item, |id| b.is_hidden(id))
            .into_iter()
            .map(|i| (i.id.clone(), crate::study::short_text(&b.effective(i)), state(&*b, &i.id, &due)))
            .collect()
    };
    if rows.is_empty() {
        return rsx! {};
    }
    let ids: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    rsx! {
        section { class: "q-behind", aria_labelledby: "q-behind-{item.id}",
            h3 { id: "q-behind-{item.id}", class: "label", {tx::BEHIND} }
            ul { class: "q-behind-list",
                for (id, text, st) in rows {
                    li { key: "{id}",
                        bdi { class: "q-behind-text", lang: "en", dir: "ltr", "{text}" }
                        span { class: "chip", {st} }
                    }
                }
            }
            button {
                class: "btn btn-tonal",
                onclick: move |_| {
                    *crate::study::START.write() = Some(crate::study::Start {
                        lectures: Some(vec![lecture.clone()]),
                        items: Some(ids.clone()),
                        minutes: crate::onboarding::session_minutes(),
                    });
                    crate::lecture::close_all();
                    crate::learn::forget();
                    let mut screen = ui.screen;
                    screen.set(crate::Screen::Study);
                },
                {tx::behind_study(ids.len())}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use batna_core::content::{Body, BookRef, Source, Status};

    /// A card under `topic` on page `page`. `facts` reads only the
    /// question's id, topic and page, so the question is one of these too.
    fn item(id: &str, topic: Option<&str>, page: u32) -> Item {
        Item {
            same_as: None,
            id: format!("hb.L01.{id}"),
            body: Body::Card { front: format!("front {id}"), back: "back".into() },
            topic: topic.map(str::to_string),
            src: Source { page, quote: None },
            status: Status::Unverified,
            update: None,
            tags: Vec::new(),
            image: None,
            marks: Vec::new(),
        }
    }

    /// One lecture, in book order: two topics share page 35, and the
    /// question's own topic also runs on to page 36.
    fn lecture(mcq_topic: Option<&str>) -> (Lecture, Item) {
        let mcq = item("900", mcq_topic, 35);
        let items = vec![
            item("001", Some("hf"), 35),
            item("002", Some("hf"), 35),
            item("003", Some("af"), 34),
            item("004", Some("af"), 35),
            item("005", Some("ie"), 35),
            item("006", Some("af"), 36),
            item("007", Some("af"), 35),
            mcq.clone(),
            item("008", None, 35),
        ];
        let lecture = Lecture {
            schema: batna_core::content::SCHEMA.into(),
            lecture: "hb.L01".into(),
            title: "Heart".into(),
            author: None,
            book: BookRef { chapter: 1, pages: [33, 40] },
            topics: Vec::new(),
            items,
        };
        (lecture, mcq)
    }

    fn ids(found: &[&Item]) -> Vec<String> {
        found.iter().map(|i| i.id.trim_start_matches("hb.L01.").to_string()).collect()
    }

    #[test]
    fn facts_come_from_the_question_s_topic_on_its_page_then_the_rest_of_the_topic() {
        let (lec, mcq) = lecture(Some("af"));
        assert_eq!(ids(&facts(&lec, &mcq, |_| false)), ["004", "007", "003", "006"]);
        let more =
            Lecture { items: [lec.items.clone(), vec![item("010", Some("af"), 35)]].concat(), ..lec.clone() };
        assert_eq!(ids(&facts(&more, &mcq, |_| false)), ["004", "007", "010", "003"]);
        assert_eq!(ids(&facts(&lec, &mcq, |id| id.ends_with("004"))), ["007", "003", "006"]);
        assert!(facts(&lec, &mcq, |_| true).is_empty());
    }

    #[test]
    fn a_question_with_no_topic_takes_its_page() {
        let (lec, mcq) = lecture(None);
        assert_eq!(ids(&facts(&lec, &mcq, |_| false)), ["001", "002", "004", "005"]);
        // No page and no topic: nothing to show.
        let bare = Item { src: Source { page: 0, quote: None }, ..mcq };
        assert!(facts(&lec, &bare, |_| false).is_empty());
    }

    #[component]
    fn Panel(lecture: String, id: String) -> Element {
        crate::store::use_provide_review();
        let item = crate::content::Library::get().lectures[&lecture]
            .items
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .clone();
        rsx! {
            crate::browser_fixture::Shell { screen: crate::Screen::Bank, focus: false,
                Behind { lecture, item }
            }
        }
    }

    #[test]
    fn a_missed_question_lists_its_cards_and_offers_a_session() {
        crate::store::use_memory_store();
        let lib = crate::content::Library::get();
        let found = lib.lectures.values().find_map(|lec| {
            lec.items
                .iter()
                .filter(|i| i.body.kind() == "mcq")
                .map(|m| (lec, m, facts(lec, m, |_| false).len()))
                .find(|(_, _, n)| *n > 0)
        });
        let Some((lec, mcq, n)) = found else { return };
        let mut dom = VirtualDom::new_with_props(
            Panel,
            PanelProps { lecture: lec.lecture.clone(), id: mcq.id.clone() },
        );
        dom.rebuild_in_place();
        let html = dioxus::ssr::render(&dom);
        assert!(html.contains(tx::BEHIND), "{html}");
        assert!(html.contains(&tx::behind_study(n)));
        // Nothing studied yet in a fresh store: every fact is new.
        assert_eq!(html.matches(tx::FACT_NEW).count(), n);
    }
}
