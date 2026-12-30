//! Today's final-review card (Mohamed, 2026-12-26): from 21 days before a
//! course's exam the plan brings no new lessons for it, and Today offers
//! one session on its mistakes, weak items and high-yield items, nearest
//! exam first (`batna_core::final_review`). And the card with the three
//! weakest topics, each opening a session on just that topic.

use std::rc::Rc;

use batna_core::final_review::{self, Course, Input, SESSION_ITEMS};
use dioxus::prelude::*;

use crate::content::Library;
use crate::i18n::final_review as tx;
use crate::stats::StudyData;
use crate::store::{self, use_review};

/// The courses in final review today, nearest exam first: courses with
/// lectures in the app that he takes now.
pub fn courses_now() -> Vec<Course> {
    let settings = crate::plan::SETTINGS.peek().clone();
    if !settings.has_exam() {
        return Vec::new();
    }
    let today = store::zone().study_day(store::now_ms());
    courses_on(&settings, today)
}

pub(crate) fn courses_on(
    settings: &batna_core::plan::PlanSettings,
    today: batna_core::plan::Day,
) -> Vec<Course> {
    let lib = Library::get();
    let has_lectures =
        |c: &str| lib.index.lectures.iter().any(|e| batna_core::program::course_of(&e.id) == c);
    let ids = lib.program.courses.iter().map(|c| c.id.as_str()).filter(|c| has_lectures(c));
    final_review::courses(settings, today, ids)
        .into_iter()
        .filter(|c| crate::courses::takes_new(&c.id))
        .collect()
}

/// Whether a lecture or lesson id belongs to a course in final review.
pub fn holds_new(review: &[Course], id: &str) -> bool {
    final_review::covers(review, id)
}

#[component]
pub fn FinalReviewCard(courses: Vec<Course>, data: Rc<StudyData>) -> Element {
    let mut ui = use_context::<crate::Ui>();
    let review = use_review();
    let weak = review.backend.borrow().weak();
    let stats = data.stats();
    let mistakes = batna_core::stats::mistakes(&data.lectures, &data.events, &data.marks, data.clock.now_ms);
    let playable = |id: &str| crate::study::is_playable(id);
    let input = Input {
        lectures: &data.lectures,
        stats: &stats,
        events: &data.events,
        marks: &data.marks,
        mistakes: &mistakes,
        weak: &weak,
        playable: &playable,
        clock: data.clock,
    };
    let (ids, counts) = final_review::session(&courses, input, SESSION_ITEMS);
    let mix = tx::mix(counts.mistakes, counts.weak, counts.high_yield).join(" · ");
    let lib = Library::get();
    rsx! {
        crate::ui::Card { class: "td-final",
            h2 { {tx::TITLE} }
            ul { class: "td-final-courses",
                for c in courses.iter() {
                    li { key: "{c.id}",
                        strong { bdi { {lib.course_short(&c.id).to_string()} } }
                        " · "
                        span { {tx::course_line(c.days_left)} }
                    }
                }
            }
            p { class: "muted small", {tx::BODY} }
            if ids.is_empty() {
                p { class: "muted", {if counts.done_today > 0 { tx::DONE_TODAY } else { tx::EMPTY }} }
            } else {
                p { class: "small td-final-mix", {mix} }
                button {
                    class: "btn btn-primary td-final-go",
                    title: tx::HINT,
                    onclick: move |_| {
                        let minutes = crate::onboarding::session_minutes();
                        *crate::study::START.write() =
                            Some(crate::study::Start { lectures: None, items: Some(ids.clone()), minutes });
                        ui.screen.set(crate::Screen::Study);
                    },
                    {tx::START}
                    {crate::icons::arrow_go()}
                }
            }
        }
    }
}

/// The three weakest topics; each row opens a session on that topic.
/// Nothing shows until there are enough answers to tell.
#[component]
pub fn WeakTopicsCard(data: Rc<StudyData>) -> Element {
    let weak = batna_core::stats::weakest_topics(&data.stats(), 3);
    if weak.is_empty() {
        return rsx! {};
    }
    let lib = Library::get();
    rsx! {
        crate::ui::Card { class: "td-weak",
            h2 { {tx::weak_head(weak.len())} }
            // Said, not only a tooltip: touch has no hover.
            p { class: "muted small", {tx::WEAK_HINT} }
            ol { class: "tap-list td-weak-list",
                for w in weak.iter() {
                    li { key: "{w.lecture}-{w.title}",
                        crate::stats::TopicButton { lecture: w.lecture.clone(), topic: w.topic.clone(), data: data.clone(),
                            span { class: "tap-row-main",
                                bdi { class: "td-weak-title", dir: "ltr", "{w.title}" }
                                span { class: "muted small", bdi { {lib.crumb(&w.lecture)} } }
                            }
                        }
                    }
                }
            }
        }
    }
}
