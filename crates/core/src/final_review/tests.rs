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
    assert_eq!(counts, Counts { mistakes: 3, weak: 0, high_yield: 3 });
    // A limit cuts the tail and the counts follow.
    let (short, counts) = session(&review, input, 2);
    assert_eq!(short, ["res.L01.002", "res.L01.001"]);
    assert_eq!(counts, Counts { mistakes: 2, weak: 0, high_yield: 0 });
    // A rejected high-yield item is left out.
    let marks = BTreeMap::from([("res.L01.003".to_string(), Status::Rejected)]);
    let (ids, _) = session(&review, Input { marks: &marks, ..input }, SESSION_ITEMS);
    assert!(!ids.contains(&"res.L01.003".to_string()));
    // So is one the player can't show.
    let (ids, _) = session(&review, Input { playable: &|id| id != "hem.L01.002", ..input }, SESSION_ITEMS);
    assert_eq!(ids.last().map(String::as_str), Some("hem.L01.003"));
}
