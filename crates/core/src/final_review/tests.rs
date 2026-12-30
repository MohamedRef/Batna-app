use super::*;
use crate::content::Lecture;
use crate::review::{Grade, Origin};
use crate::stats::Clock;

const DAY_MS: i64 = 86_400_000;
const NOW: i64 = 20_000 * DAY_MS + 12 * 3_600_000;

fn lecture(id: &str, items: &[(&str, &[&str])]) -> Lecture {
    let mut yaml = format!(
        "schema: batna.content/v1\nlecture: {id}\ntitle: T\nbook: {{ chapter: 1, pages: [1, 2] }}\ntopics:\n  - {{ id: a, title: Topic A }}\nitems:\n"
    );
    for (n, tags) in items {
        yaml.push_str(&format!(
            "  - id: {id}.{n}\n    kind: card\n    topic: a\n    front: F\n    back: B\n    src: {{ page: 1 }}\n    status: unverified\n    tags: [{}]\n",
            tags.join(", ")
        ));
    }
    serde_yaml_ng::from_str(&yaml).unwrap()
}

fn ev(id: &str, grade: Grade, days_ago: i64) -> ReviewEvent {
    ReviewEvent {
        item_id: id.into(),
        grade,
        origin: Origin::Review,
        at_ms: NOW - days_ago * DAY_MS,
        took_ms: 5000,
        confidence: None,
        reason: None,
    }
}

fn settings(today: Day) -> PlanSettings {
    let mut s = PlanSettings { exam: Some(today.plus(60)), ..PlanSettings::default() };
    s.course_exams.insert("res".into(), today.plus(9));
    s.course_exams.insert("hem".into(), today.plus(20));
    s.course_exams.insert("hb".into(), today.plus(-2)); // already past
    s
}

#[test]
fn courses_within_21_days_nearest_exam_first() {
    let today = Day(20_000);
    let s = settings(today);
    let got = courses(&s, today, ["hem", "rheum", "res", "hb", "res"]);
    let ids: Vec<&str> = got.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["res", "hem"], "rheum takes the general day (60 days), hb's exam is past");
    assert_eq!(got[0].days_left, 9);
    assert!(covers(&got, "res.L08.012"));
    assert!(!covers(&got, "rheum.L01"));
    // Day 22 is outside; day 21 and the exam day itself are inside.
    let mut s = PlanSettings::default();
    s.course_exams.insert("res".into(), today.plus(22));
    assert!(courses(&s, today, ["res"]).is_empty());
    s.course_exams.insert("res".into(), today.plus(21));
    assert_eq!(courses(&s, today, ["res"]).len(), 1);
    s.course_exams.insert("res".into(), today);
    assert_eq!(courses(&s, today, ["res"])[0].days_left, 0);
}

#[test]
fn an_old_ten_day_plan_still_gets_the_21_day_window() {
    let s = PlanSettings { final_days: 10, ..PlanSettings::default() };
    assert_eq!(s.final_window(), 21);
    assert_eq!(s.final_from(Day(100)), Day(79));
}

#[test]
fn session_orders_mistakes_weak_then_high_yield_by_nearest_exam() {
    let today = Day(20_000);
    let lectures = vec![
        lecture("hem.L01", &[("001", &[]), ("002", &["high-yield"]), ("003", &[])]),
        lecture("res.L01", &[("001", &[]), ("002", &[]), ("003", &["high-yield"]), ("004", &["high-yield"])]),
        lecture("rheum.L01", &[("001", &["high-yield"])]),
    ];
    let events = [
        ev("res.L01.001", Grade::Again, 2), // a mistake, still weak
        ev("res.L01.002", Grade::Good, 3),
        ev("res.L01.002", Grade::Again, 1), // weak (last answer a miss), and a mistake
        ev("res.L01.004", Grade::Good, 1),  // high-yield, seen
        ev("hem.L01.003", Grade::Again, 1),
        ev("rheum.L01.001", Grade::Again, 1), // not in final review
    ];
    let marks = BTreeMap::new();
    let clock = Clock { now_ms: NOW, zone: crate::zone::Zone::fixed(0), rollover_hour: 4 };
    let stats = stats::lecture_stats(&lectures, &events, &marks, clock);
    let mistakes = stats::mistakes(&lectures, &events, &marks, NOW);
    let weak: BTreeSet<String> =
        ["res.L01.001", "res.L01.002", "hem.L01.003", "rheum.L01.001"].map(String::from).into();
    let input = Input {
        lectures: &lectures,
        stats: &stats,
        events: &events,
        marks: &marks,
        mistakes: &mistakes,
        weak: &weak,
        playable: &|_| true,
        clock,
    };
    let review = courses(&settings(today), today, ["res", "hem", "rheum"]);
    let (ids, counts) = session(&review, input, SESSION_ITEMS);
    assert_eq!(
        ids,
        [
            // res first (exam in 9 days): its mistakes, newest miss first…
            "res.L01.002",
            "res.L01.001",
            // …then high-yield, seen first (too few answers yet for a weakest topic).
            "res.L01.004",
            "res.L01.003",
            // hem (20 days): the mistake, then high-yield.
            "hem.L01.003",
            "hem.L01.002",
        ]
    );
    assert_eq!(counts, Counts { mistakes: 3, weak: 0, high_yield: 3, done_today: 0 });
    // A limit cuts the tail and the counts follow.
    let (short, counts) = session(&review, input, 2);
    assert_eq!(short, ["res.L01.002", "res.L01.001"]);
    assert_eq!(counts, Counts { mistakes: 2, weak: 0, high_yield: 0, done_today: 0 });
    // A rejected high-yield item is left out.
    let marks = BTreeMap::from([("res.L01.003".to_string(), Status::Rejected)]);
    let (ids, _) = session(&review, Input { marks: &marks, ..input }, SESSION_ITEMS);
    assert!(!ids.contains(&"res.L01.003".to_string()));
    // So is one the player can't show.
    let (ids, _) = session(&review, Input { playable: &|id| id != "hem.L01.002", ..input }, SESSION_ITEMS);
    assert_eq!(ids.last().map(String::as_str), Some("hem.L01.003"));
}

/// The session's input over `lectures` and `events`, every item weak that
/// was last missed, at [`NOW`].
fn run(lectures: &[Lecture], events: &[ReviewEvent], review: &[Course]) -> (Vec<String>, Counts) {
    let marks = BTreeMap::new();
    let clock = Clock { now_ms: NOW, zone: crate::zone::Zone::fixed(0), rollover_hour: 4 };
    let stats = stats::lecture_stats(lectures, events, &marks, clock);
    let mistakes = stats::mistakes(lectures, events, &marks, NOW);
    let mut weak = BTreeSet::new();
    for e in events {
        if e.grade == Grade::Again {
            weak.insert(e.item_id.clone());
        } else {
            weak.remove(&e.item_id);
        }
    }
    let input = Input {
        lectures,
        stats: &stats,
        events,
        marks: &marks,
        mistakes: &mistakes,
        weak: &weak,
        playable: &|_| true,
        clock,
    };
    session(review, input, SESSION_ITEMS)
}

#[test]
fn items_answered_today_wait_so_a_second_tap_brings_the_next() {
    let today = Day(20_000);
    let lectures =
        vec![lecture("res.L01", &[("001", &["high-yield"]), ("002", &["high-yield"]), ("003", &[])])];
    let review = courses(&settings(today), today, ["res"]);
    let before = [ev("res.L01.001", Grade::Good, 3), ev("res.L01.003", Grade::Again, 2)];
    let (ids, _) = run(&lectures, &before, &review);
    assert_eq!(ids, ["res.L01.003", "res.L01.001", "res.L01.002"]);
    // He does that session today: the next tap brings nothing he just
    // answered (they come back tomorrow), and says why it is empty.
    let mut after = before.to_vec();
    for id in &ids {
        after.push(ev(id, Grade::Good, 0));
    }
    let (ids, counts) = run(&lectures, &after, &review);
    assert!(ids.is_empty(), "{ids:?}");
    assert_eq!(counts.done_today, 3);
    // Tomorrow they are back.
    let tomorrow: Vec<ReviewEvent> =
        after.iter().map(|e| ReviewEvent { at_ms: e.at_ms - DAY_MS, ..e.clone() }).collect();
    assert_eq!(run(&lectures, &tomorrow, &review).0.len(), 3);
}

#[test]
fn same_as_twins_come_once_and_share_what_was_seen() {
    let today = Day(20_000);
    let mut lectures = vec![
        lecture("res.L01", &[("001", &["high-yield"]), ("002", &["high-yield"])]),
        lecture("res.L02", &[("001", &["high-yield"])]),
    ];
    lectures[1].items[0].same_as = Some("res.L01.001".into());
    let review = courses(&settings(today), today, ["res"]);
    // Nothing answered: one of the pair, then the other item.
    let (ids, _) = run(&lectures, &[], &review);
    assert_eq!(ids, ["res.L01.001", "res.L01.002"]);
    // The twin answered (an answer to either counts for both): the pair is
    // seen, so it comes before the unseen item, once.
    let (ids, _) = run(&lectures, &[ev("res.L02.001", Grade::Good, 2)], &review);
    assert_eq!(ids, ["res.L01.001", "res.L01.002"]);
    // Answered today under the twin's id: the pair waits for tomorrow.
    let (ids, counts) = run(&lectures, &[ev("res.L02.001", Grade::Good, 0)], &review);
    assert_eq!(ids, ["res.L01.002"]);
    assert_eq!(counts.done_today, 1);
}

#[test]
fn courses_with_one_exam_day_bring_every_mistake_before_any_high_yield() {
    let today = Day(20_000);
    let mut s = PlanSettings::default();
    s.course_exams.insert("hem".into(), today.plus(5));
    s.course_exams.insert("res".into(), today.plus(5));
    s.course_exams.insert("hb".into(), today.plus(15));
    let lectures = vec![
        lecture("hem.L01", &[("001", &["high-yield"]), ("002", &["high-yield"]), ("003", &[])]),
        lecture("res.L01", &[("001", &[]), ("002", &["high-yield"])]),
        lecture("hb.L01", &[("001", &[])]),
    ];
    let events = [
        ev("hem.L01.003", Grade::Again, 2),
        ev("res.L01.001", Grade::Again, 1),
        ev("hb.L01.001", Grade::Again, 1),
    ];
    let review = courses(&s, today, ["hem", "res", "hb"]);
    let (ids, counts) = run(&lectures, &events, &review);
    assert_eq!(
        ids,
        [
            // hem and res share the nearest exam: both their mistakes first…
            "res.L01.001",
            "hem.L01.003",
            // …then both their high-yield items.
            "hem.L01.001",
            "hem.L01.002",
            "res.L01.002",
            // hb's exam is later.
            "hb.L01.001",
        ]
    );
    assert_eq!(counts.mistakes, 3);
}
