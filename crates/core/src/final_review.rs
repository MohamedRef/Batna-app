//! Final review: from [`FINAL_REVIEW_DAYS`] days before a course's exam,
//! Today stops new lessons for it and brings a final-review session
//! instead (Mohamed, 2026-12-26).
//!
//! The session takes, exam day by exam day with the nearest first:
//! 1. **Mistakes**: the mistakes log ([`stats::mistakes_session`] order:
//!    sure misses first, then most missed, then newest).
//! 2. **Weak items**: items whose last answer was a miss.
//! 3. **Weakest topics**: the seen items of the course's weakest topics.
//! 4. **High-yield**: items tagged `high-yield`, seen ones first.
//!
//! Courses sharing an exam day go together, source by source. Each item
//! (a `same_as` pair counts as one) comes once, items answered today wait
//! for tomorrow, rejected items are left out, and a course whose
//! exam is past or further than the window is not in final review.

use std::collections::{BTreeMap, BTreeSet};

use crate::content::{Lecture, Status};
pub use crate::plan::FINAL_REVIEW_DAYS;
use crate::plan::{Day, PlanSettings};
use crate::review::ReviewEvent;
use crate::srs::Twins;
use crate::stats::{self, Clock, LectureStats, MistakeGroup};

/// Items in one final-review session at most; a second tap brings the next.
pub const SESSION_ITEMS: usize = 40;
/// Weakest topics per course that feed the session.
const WEAK_TOPICS: usize = 3;
const HIGH_YIELD: &str = "high-yield";

/// A course in final review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Course {
    /// `res`.
    pub id: String,
    pub exam: Day,
    /// Calendar days from today to the exam (0 on the exam day).
    pub days_left: i32,
}

/// The courses whose exam is today or within the final window, nearest
/// exam first (then by id). `courses` are the course ids to consider.
pub fn courses<'a>(
    settings: &PlanSettings,
    today: Day,
    courses: impl IntoIterator<Item = &'a str>,
) -> Vec<Course> {
    let window = settings.final_window() as i32;
    let mut out: Vec<Course> = courses
        .into_iter()
        .filter_map(|id| {
            let exam = settings.exam_for(id)?;
            let days_left = today.until(exam);
            (0..=window).contains(&days_left).then(|| Course { id: id.to_string(), exam, days_left })
        })
        .collect();
    out.sort_by(|a, b| a.exam.cmp(&b.exam).then_with(|| a.id.cmp(&b.id)));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/// Whether a course, lecture or item id belongs to a course in `review`.
pub fn covers(review: &[Course], id: &str) -> bool {
    let course = id.split_once('.').map_or(id, |(c, _)| c);
    review.iter().any(|c| c.id == course)
}

/// Everything the session reads besides the courses.
#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub lectures: &'a [Lecture],
    pub stats: &'a [LectureStats],
    pub events: &'a [ReviewEvent],
    pub marks: &'a BTreeMap<String, Status>,
    /// The mistakes log (`stats::mistakes`).
    pub mistakes: &'a [MistakeGroup],
    /// Items whose last answer was a miss.
    pub weak: &'a BTreeSet<String>,
    /// Items the study player can show; the rest are left out.
    pub playable: &'a dyn Fn(&str) -> bool,
    /// Today's study day: items answered on it wait for tomorrow.
    pub clock: Clock,
}

/// Why an item is in the session, for the counts on Today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub mistakes: usize,
    pub weak: usize,
    pub high_yield: usize,
    /// Items the session would bring but he already answered today: when
    /// the session is empty, this says it is done for today.
    pub done_today: usize,
}

#[derive(Clone, Copy)]
enum Why {
    Mistake,
    Weak,
    HighYield,
}

/// The session's item ids in order, at most `limit`, and how many came
/// from each source (each item counted once, under the first source that
/// brought it).
///
/// Courses sharing an exam day are taken together, source by source (all
/// their mistakes before any of their high-yield items), so one course's
/// long high-yield list never crowds out another's mistakes; an earlier
/// exam day comes first. A `same_as` pair is one item (an answer to either
/// counts for both), and an item answered today waits for tomorrow, so a
/// second tap brings the next items rather than the same ones.
pub fn session(review: &[Course], input: Input, limit: usize) -> (Vec<String>, Counts) {
    let twins = Twins::new(
        input
            .lectures
            .iter()
            .flat_map(|l| &l.items)
            .filter_map(|i| i.same_as.as_ref().map(|t| (i.id.clone(), t.clone()))),
    );
    let mut out: Vec<(String, Why)> = Vec::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut waiting: BTreeSet<String> = BTreeSet::new();
    let today = input.clock.today();
    let seen: BTreeSet<&str> = input.events.iter().map(|e| twins.key(&e.item_id)).collect();
    let done: BTreeSet<&str> = input
        .events
        .iter()
        .filter(|e| input.clock.day_of(e.at_ms) == today)
        .map(|e| twins.key(&e.item_id))
        .collect();
    let rejected = |id: &str, file: Status| input.marks.get(id).copied().unwrap_or(file) == Status::Rejected;
    let mut push = |id: &str, why: Why| {
        if !(input.playable)(id) {
            return;
        }
        let key = twins.key(id);
        if done.contains(key) {
            waiting.insert(key.to_string());
        } else if taken.insert(key.to_string()) {
            out.push((id.to_string(), why));
        }
    };
    for group in review.chunk_by(|a, b| a.exam == b.exam) {
        let of = |id: &str| covers(group, id);
        let lectures: Vec<&Lecture> = input.lectures.iter().filter(|l| of(&l.lecture)).collect();
        // 1. Mistakes.
        let groups: Vec<MistakeGroup> = input.mistakes.iter().filter(|g| of(&g.lecture)).cloned().collect();
        for id in stats::mistakes_session(&groups) {
            push(&id, Why::Mistake);
        }
        // 2. Weak items, in book order.
        for item in lectures.iter().flat_map(|l| &l.items) {
            if input.weak.contains(&item.id) && !rejected(&item.id, item.status) {
                push(&item.id, Why::Weak);
            }
        }
        // 3. Each course's weakest topics: what he has seen of them.
        for course in group {
            let rows: Vec<LectureStats> =
                input.stats.iter().filter(|s| covers(std::slice::from_ref(course), &s.id)).cloned().collect();
            let topics = stats::weakest_topics(&rows, WEAK_TOPICS);
            for id in stats::topics_session(input.lectures, &topics, input.events, input.marks) {
                if seen.contains(twins.key(&id)) {
                    push(&id, Why::Weak);
                }
            }
        }
        // 4. High-yield: seen first, then the ones he hasn't met yet.
        let high: Vec<&str> = lectures
            .iter()
            .flat_map(|l| &l.items)
            .filter(|i| i.tags.iter().any(|t| t == HIGH_YIELD) && !rejected(&i.id, i.status))
            .map(|i| i.id.as_str())
            .collect();
        let (old, new): (Vec<&str>, Vec<&str>) =
            high.into_iter().partition(|id| seen.contains(twins.key(id)));
        for id in old.into_iter().chain(new) {
            push(id, Why::HighYield);
        }
    }
    out.truncate(limit);
    let mut counts = Counts { done_today: waiting.len(), ..Counts::default() };
    for (_, why) in &out {
        match why {
            Why::Mistake => counts.mistakes += 1,
            Why::Weak => counts.weak += 1,
            Why::HighYield => counts.high_yield += 1,
        }
    }
    (out.into_iter().map(|(id, _)| id).collect(), counts)
}

#[cfg(test)]
mod tests;
