//! The exam planner: spreads the items Mohamed hasn't seen yet over the study
//! days left before his exam, so that every lecture is seen at least twice
//! and the last days stay free for mock exams and weak topics.
//!
//! The plan is a pure function of today's progress, so it is recomputed every
//! day: a missed day never piles up as "debt", it only nudges the next days'
//! targets up a little.
//!
//! Rules, stated once:
//! - **Final window (final review):** the last
//!   [`PlanSettings::final_window`] days before the exam, never fewer than
//!   [`FINAL_REVIEW_DAYS`] (Mohamed, 2026-12-26), bring no new items or
//!   lessons. Study days there alternate a mock exam and a final-review
//!   session (mistakes, weak items, high-yield; `final_review`).
//! - **Learn window:** the study days before that. New items end at the
//!   *first-pass deadline*, which leaves the last part of the window
//!   ([`SECOND_PASS_SHARE`], at least [`MIN_SECOND_PASS_DAYS`] study days when
//!   the window allows) for a second pass, where every lecture gets a revisit
//!   session.
//! - **Review cap:** each new item is expected back on the study days at
//!   [`REVIEW_LADDER`] after it is learned (a typical FSRS ladder at 90%
//!   retention). A day takes no more new items than keep every later day's
//!   expected reviews under [`PlanSettings::review_cap`]. Items that don't fit
//!   spill into the second pass, then the plan says it is tight and how many
//!   extra study days a week would make it fit.
//! - **One exam day per course** (Mohamed, 2026-12-09): each course may have
//!   its own exam day ([`PlanSettings::course_exams`]); a course without one
//!   uses the general [`PlanSettings::exam`]. Courses whose exams share a day
//!   form one *exam group*. The nearest exam comes first: new items are taken
//!   earliest exam first, and each day takes enough to finish every group
//!   before its own first-pass deadline (earliest-deadline-first pacing). The
//!   final window and the second pass belong to each group: the days before
//!   an exam (and after the previous one) are that exam's.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A calendar day, counted from 1970-01-01. Local dates only: the app turns a
/// clock reading into a `Day` with the study-day rollover (4 am).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Day(pub i32);

impl Day {
    /// The day of a civil date (proleptic Gregorian). `None` for a date that
    /// doesn't exist, such as February 30.
    pub fn from_ymd(year: i32, month: u32, day: u32) -> Option<Day> {
        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        // Howard Hinnant's days_from_civil.
        let y = if month <= 2 { year - 1 } else { year };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = month as i32;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i32 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Some(Day(era * 146_097 + doe - 719_468))
    }

    /// The civil date of this day: (year, month, day).
    pub fn ymd(self) -> (i32, u32, u32) {
        let z = self.0 + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = yoe + era * 400 + i32::from(m <= 2);
        (y, m, d)
    }

    /// Parses `YYYY-MM-DD`, the value of an HTML date input.
    pub fn parse(text: &str) -> Option<Day> {
        let mut parts = text.trim().splitn(3, '-');
        let y = parts.next()?.parse().ok()?;
        let m = parts.next()?.parse().ok()?;
        let d = parts.next()?.parse().ok()?;
        Day::from_ymd(y, m, d)
    }

    /// `YYYY-MM-DD`.
    pub fn iso(self) -> String {
        let (y, m, d) = self.ymd();
        format!("{y:04}-{m:02}-{d:02}")
    }

    /// 0 = Saturday … 6 = Friday: the Egyptian week, which starts on Saturday.
    pub fn weekday(self) -> usize {
        // 1970-01-01 was a Thursday, index 5 in this week.
        (self.0 + 5).rem_euclid(7) as usize
    }

    /// The study day of a moment: local time shifted back by the rollover
    /// hour, so a session at 1 am still counts for the evening before.
    pub fn from_unix_ms(ms: i64, utc_offset_min: i32, rollover_hour: u32) -> Day {
        let local = ms + i64::from(utc_offset_min) * 60_000 - i64::from(rollover_hour) * 3_600_000;
        Day(local.div_euclid(86_400_000) as i32)
    }

    pub fn plus(self, days: i32) -> Day {
        Day(self.0 + days)
    }

    /// Days from `self` to `later` (negative if `later` is earlier).
    pub fn until(self, later: Day) -> i32 {
        later.0 - self.0
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Share of the learn window kept for the second pass.
pub const SECOND_PASS_SHARE: f32 = 0.3;
/// The second pass gets at least this many study days when the window has room.
pub const MIN_SECOND_PASS_DAYS: usize = 7;
/// Study days after learning on which a new item is expected back.
pub const REVIEW_LADDER: [usize; 4] = [1, 3, 7, 14];
/// Default daily cap on expected reviews.
pub const DEFAULT_REVIEW_CAP: u32 = 150;
/// Default length of the final window, in days.
pub const DEFAULT_FINAL_DAYS: u32 = FINAL_REVIEW_DAYS;
/// The final window is never shorter than this: from 21 days before a
/// course's exam, Today stops new lessons and brings final review instead
/// (Mohamed, 2026-12-26). Plans saved earlier hold `final_days: 10`.
pub const FINAL_REVIEW_DAYS: u32 = 21;
/// The furthest exam day the planner takes, in days from today: a typo like
/// 2207 would otherwise spread the items to a trickle over decades (#249).
pub const MAX_DAYS_AHEAD: i32 = 3 * 366;
/// The highest daily review cap the planner accepts (set by hand).
pub const MAX_REVIEW_CAP: u32 = 1000;
/// The highest daily review cap a tight plan suggests, twice the default:
/// past it the plan says high-yield first. 700 a day was offered as the
/// calm fix (Mohamed chose this ceiling, 2026-11-21, #1437).
pub const MAX_SUGGESTED_CAP: u32 = 2 * DEFAULT_REVIEW_CAP;

/// An exam day the planner accepts: after today and within [`MAX_DAYS_AHEAD`].
pub fn exam_day_ok(today: Day, exam: Day) -> bool {
    exam > today && today.until(exam) <= MAX_DAYS_AHEAD
}

/// What Mohamed sets in the planner. LWW-synced as one settings row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanSettings {
    /// Daily time available for lessons, review and practice together.
    #[serde(default = "default_daily_minutes")]
    pub daily_minutes: u32,
    /// The exam day. `None` until Mohamed sets it in the app.
    pub exam: Option<Day>,
    /// Study days of the week, indexed like [`Day::weekday`] (Saturday first).
    pub weekdays: [bool; 7],
    pub review_cap: u32,
    pub final_days: u32,
    /// Each course's own exam day, by course id (`res` → 2027-01-04). A
    /// course missing here takes [`PlanSettings::exam`]. Always written,
    /// even empty, so the app can tell a plan saved before this field.
    #[serde(default)]
    pub course_exams: BTreeMap<String, Day>,
}

fn default_daily_minutes() -> u32 {
    60
}

impl Default for PlanSettings {
    fn default() -> Self {
        Self {
            daily_minutes: default_daily_minutes(),
            exam: None,
            // Saturday to Thursday; Friday off.
            weekdays: [true, true, true, true, true, true, false],
            review_cap: DEFAULT_REVIEW_CAP,
            final_days: DEFAULT_FINAL_DAYS,
            course_exams: BTreeMap::new(),
        }
    }
}

impl PlanSettings {
    pub fn days_per_week(&self) -> usize {
        self.weekdays.iter().filter(|on| **on).count()
    }

    fn is_study_day(&self, day: Day) -> bool {
        self.weekdays[day.weekday()]
    }

    /// The exam day for a course, lecture or item id: the course's own,
    /// else the general one.
    pub fn exam_for(&self, id: &str) -> Option<Day> {
        let course = id.split_once('.').map_or(id, |(c, _)| c);
        self.course_exams.get(course).copied().or(self.exam)
    }

    /// Days before an exam that bring no new items: the saved
    /// `final_days`, at least [`FINAL_REVIEW_DAYS`].
    pub fn final_window(&self) -> u32 {
        self.final_days.max(FINAL_REVIEW_DAYS)
    }

    /// The first day of the final window of an exam on `exam`.
    pub fn final_from(&self, exam: Day) -> Day {
        exam.plus(-(self.final_window() as i32))
    }

    /// Whether any exam day is set, general or per course.
    pub fn has_exam(&self) -> bool {
        self.exam.is_some() || !self.course_exams.is_empty()
    }

    /// The furthest exam day set, general or per course.
    pub fn last_exam(&self) -> Option<Day> {
        self.exam.into_iter().chain(self.course_exams.values().copied()).max()
    }
}

/// Courses whose exams fall on one day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExamGroup {
    pub day: Day,
    /// The first day of this exam's final window.
    pub final_from: Day,
    /// Course ids with lectures in the plan, in lecture order. Empty for the
    /// general exam day when every planned course has its own.
    pub courses: Vec<String>,
    /// Items left unseen in these courses.
    pub left: u32,
}

/// One lecture's progress, in book order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LectureProgress {
    /// `hb.L01`.
    pub id: String,
    /// Items in the app (rejected items left out).
    pub total: u32,
    /// Items answered at least once.
    pub seen: u32,
    /// Items answered at least twice, on different days.
    pub seen_twice: u32,
}

/// Everything the planner reads besides the settings.
#[derive(Debug, Clone, Copy)]
pub struct PlanInput<'a> {
    pub today: Day,
    pub lectures: &'a [LectureProgress],
    /// Reviews already due per calendar day from FSRS, today first (overdue
    /// cards count on today). Empty when nothing is scheduled yet.
    pub review_forecast: &'a [u32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Focus {
    /// New items, plus the day's reviews.
    Learn,
    /// Second pass: revisit whole lectures, plus reviews and any spill-over.
    Revisit,
    /// Final window: a mock exam.
    Mock,
    /// Final window: the weakest topics.
    WeakTopics,
    /// Not a study day.
    Rest,
}

/// One day of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayPlan {
    pub day: Day,
    pub focus: Focus,
    /// New items to learn.
    pub new: u32,
    /// Lectures the new items come from, in order.
    pub new_lectures: Vec<String>,
    /// Lectures to revisit as a whole (second pass).
    pub revisit: Vec<String>,
    /// Expected reviews: FSRS's forecast plus the plan's own new items.
    pub reviews: u32,
    /// The exam this day works towards: the nearest one after it.
    pub exam: Option<Day>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanStatus {
    /// No exam date yet.
    NoExamDate,
    /// No study day ticked.
    NoStudyDays,
    /// The exam day is today or past.
    ExamDone,
    /// Inside the final window: no new items left to plan.
    FinalWindow,
    /// Everything fits before the first-pass deadline.
    OnTrack,
    /// Fits only by using the second pass for new items.
    Snug,
    /// `left_over` items don't fit before the final window; `fix` says what
    /// would make them fit.
    Tight { left_over: u32, fix: TightFix },
}

/// What would make a tight plan fit, checked by re-planning (#251).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TightFix {
    /// This many more study days a week.
    MoreDays(u32),
    /// A daily review cap of this much (up to [`MAX_SUGGESTED_CAP`]).
    HigherCap(u32),
    /// Neither is enough before the final window: high-yield first.
    HighYield,
    /// Already inside the final window: no learn days are left to change.
    FinalWindow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub status: PlanStatus,
    /// Every day from today to the day before the exam.
    pub days: Vec<DayPlan>,
    /// Study days from today to the day before the exam.
    pub study_days_left: u32,
    /// The first day of the nearest exam's final window.
    pub final_from: Option<Day>,
    /// The exams still ahead, nearest first: the priority order.
    pub exams: Vec<ExamGroup>,
    pub total: u32,
    pub seen: u32,
    pub seen_twice: u32,
}

impl Plan {
    /// Today's entry (`None` once the exam is past or without a date).
    pub fn today(&self) -> Option<&DayPlan> {
        self.days.first()
    }

    /// The next day that isn't a rest day, today included.
    pub fn next_study_day(&self) -> Option<&DayPlan> {
        self.days.iter().find(|d| d.focus != Focus::Rest)
    }
}

/// Builds the plan. See the module docs for the rules.
pub fn plan(settings: &PlanSettings, input: PlanInput) -> Plan {
    let sums = |ls: &[&LectureProgress]| {
        (
            ls.iter().map(|l| l.total).sum(),
            ls.iter().map(|l| l.seen.min(l.total)).sum(),
            ls.iter().map(|l| l.seen_twice.min(l.total)).sum(),
        )
    };
    let all: Vec<&LectureProgress> = input.lectures.iter().collect();
    let (total, seen, seen_twice) = sums(&all);
    let mut out = Plan {
        status: PlanStatus::NoExamDate,
        days: Vec::new(),
        study_days_left: 0,
        final_from: None,
        exams: Vec::new(),
        total,
        seen,
        seen_twice,
    };
    if !settings.has_exam() {
        return out;
    }
    let far = input.today.plus(MAX_DAYS_AHEAD);
    let exam_of = |id: &str| settings.exam_for(id).map(|e| e.min(far));
    // The exams still ahead: the general day, and each planned lecture's.
    let mut days: Vec<Day> = settings
        .exam
        .map(|e| e.min(far))
        .into_iter()
        .chain(input.lectures.iter().filter_map(|l| exam_of(&l.id)))
        .filter(|d| *d > input.today)
        .collect();
    days.sort();
    days.dedup();
    if days.is_empty() {
        out.status = PlanStatus::ExamDone;
        out.final_from = settings.exam.map(|e| settings.final_from(e));
        return out;
    }
    let planned: Vec<(&LectureProgress, usize)> = input
        .lectures
        .iter()
        .filter_map(|l| {
            let e = exam_of(&l.id)?;
            days.binary_search(&e).ok().map(|g| (l, g))
        })
        .collect();
    let refs: Vec<&LectureProgress> = planned.iter().map(|(l, _)| *l).collect();
    (out.total, out.seen, out.seen_twice) = sums(&refs);
    out.exams = days
        .iter()
        .enumerate()
        .map(|(g, &day)| {
            let mut courses: Vec<String> = Vec::new();
            for (l, _) in planned.iter().filter(|(_, lg)| *lg == g) {
                let c = l.id.split_once('.').map_or(l.id.as_str(), |(c, _)| c);
                if !courses.iter().any(|x| x == c) {
                    courses.push(c.to_string());
                }
            }
            let left =
                planned.iter().filter(|(_, lg)| *lg == g).map(|(l, _)| l.total.saturating_sub(l.seen)).sum();
            ExamGroup { day, final_from: settings.final_from(day), courses, left }
        })
        .collect();
    out.final_from = out.exams.first().map(|g| g.final_from);
    if settings.days_per_week() == 0 {
        out.status = PlanStatus::NoStudyDays;
        return out;
    }
    let built = build(settings, input, &planned, &days);
    out.study_days_left = built.days.iter().filter(|d| d.focus != Focus::Rest).count() as u32;
    out.days = built.days;
    out.status = match built.left_over {
        0 if built.learn_days == 0 => PlanStatus::FinalWindow,
        0 if built.used_second_pass => PlanStatus::Snug,
        0 => PlanStatus::OnTrack,
        left_over if built.learn_days == 0 => PlanStatus::Tight { left_over, fix: TightFix::FinalWindow },
        left_over => PlanStatus::Tight { left_over, fix: tight_fix(settings, input, &planned, &days) },
    };
    out
}

struct Built {
    days: Vec<DayPlan>,
    learn_days: usize,
    left_over: u32,
    used_second_pass: bool,
}

/// `planned` pairs each lecture with its exam group (an index into `exams`,
/// which is sorted and holds only days after today).
fn build(
    settings: &PlanSettings,
    input: PlanInput,
    planned: &[(&LectureProgress, usize)],
    exams: &[Day],
) -> Built {
    let final_from: Vec<Day> = exams.iter().map(|&e| settings.final_from(e)).collect();
    let last = *exams.last().expect("at least one exam");
    // The group each day works towards: the nearest exam after it.
    let group_of = |day: Day| exams.iter().position(|e| *e > day).unwrap_or(exams.len() - 1);
    let mut days: Vec<DayPlan> = (0..input.today.until(last))
        .map(|i| {
            let day = input.today.plus(i);
            let g = group_of(day);
            let focus = if !settings.is_study_day(day) {
                Focus::Rest
            } else if day >= final_from[g] {
                Focus::Mock // alternated below
            } else {
                Focus::Learn
            };
            DayPlan {
                day,
                focus,
                new: 0,
                new_lectures: Vec::new(),
                revisit: Vec::new(),
                reviews: 0,
                exam: Some(exams[g]),
            }
        })
        .collect();

    // Each final window: mock first, then weak topics, alternating.
    for &exam in exams {
        let in_group = |d: &&mut DayPlan| d.focus == Focus::Mock && d.exam == Some(exam);
        for (n, d) in days.iter_mut().filter(in_group).enumerate() {
            if n % 2 == 1 {
                d.focus = Focus::WeakTopics;
            }
        }
    }

    // Study days in index order; reviews on rest days roll to the next one.
    let study: Vec<usize> = (0..days.len()).filter(|&i| days[i].focus != Focus::Rest).collect();
    let mut load = vec![0u32; study.len()];
    let mut slot = 0;
    for i in 0..days.len() {
        while slot < study.len() && study[slot] < i {
            slot += 1;
        }
        let due = input.review_forecast.get(i).copied().unwrap_or(0);
        if let Some(l) = load.get_mut(slot.min(study.len().saturating_sub(1))) {
            *l += due;
        }
    }

    // Learn days in order. Each group's second pass is the end of its own
    // learn days (those after the previous exam).
    let learn: Vec<usize> = (0..study.len()).filter(|&s| days[study[s]].focus == Focus::Learn).collect();
    let learn_group: Vec<usize> = learn.iter().map(|&s| group_of(days[study[s]].day)).collect();
    let mut second = vec![0usize; exams.len()];
    for (g, n) in second.iter_mut().enumerate() {
        let own: Vec<usize> = (0..learn.len()).filter(|&k| learn_group[k] == g).collect();
        *n = second_pass_days(own.len());
        for &k in &own[own.len() - *n..] {
            days[study[learn[k]]].focus = Focus::Revisit;
        }
    }
    // Per group: learn days before its final window (`usable`), and how many
    // of those come before its own second pass (`first_end`).
    let usable: Vec<usize> = (0..exams.len())
        .map(|g| learn.iter().filter(|&&s| days[study[s]].day < final_from[g]).count())
        .collect();
    let first_end: Vec<usize> = (0..exams.len()).map(|g| usable[g] - second[g]).collect();

    // New items, nearest exam first; within one, lectures already started
    // come first, then book order.
    let mut order: Vec<(usize, bool, usize)> = planned
        .iter()
        .enumerate()
        .filter(|(_, (l, _))| l.total > l.seen)
        .map(|(n, (l, g))| (*g, l.seen == 0, n))
        .collect();
    order.sort();
    let mut queue: Vec<(String, u32, usize)> = order
        .into_iter()
        .map(|(g, _, n)| (planned[n].0.id.clone(), planned[n].0.total - planned[n].0.seen, g))
        .collect();
    let mut left = vec![0u32; exams.len()];
    for (_, n, g) in &queue {
        left[*g] += n;
    }
    let mut stranded = 0;
    let mut used_second_pass = false;
    for (k, &s) in learn.iter().enumerate() {
        // Groups past their last learn day keep what is left.
        for g in 0..exams.len() {
            if k >= usable[g] && left[g] > 0 {
                stranded += left[g];
                left[g] = 0;
                queue.retain(|(_, _, qg)| *qg != g);
            }
        }
        if queue.is_empty() {
            break;
        }
        // Enough today that every exam's items (and all earlier exams') fit
        // in the learn days left before its deadline.
        let mut wanted = 0;
        let mut upto = 0;
        for g in 0..exams.len() {
            upto += left[g];
            if k >= usable[g] {
                continue;
            }
            let days_left = if k < first_end[g] { first_end[g] - k } else { usable[g] - k } as u32;
            wanted = wanted.max(upto.div_ceil(days_left));
        }
        // A day already at the cap learns nothing new; otherwise every day the
        // new items come back on must stay under it.
        let room = if load[s] >= settings.review_cap {
            0
        } else {
            REVIEW_LADDER
                .iter()
                .filter_map(|o| load.get(s + o))
                .map(|l| settings.review_cap.saturating_sub(*l))
                .min()
                .unwrap_or(settings.review_cap)
        };
        let new = wanted.min(room).min(left.iter().sum());
        if new == 0 {
            continue;
        }
        for o in REVIEW_LADDER {
            if let Some(l) = load.get_mut(s + o) {
                *l += new;
            }
        }
        let d = &mut days[study[s]];
        let mut take = new;
        while take > 0 {
            let Some(head) = queue.first_mut() else { break };
            let n = head.1.min(take);
            let g = head.2;
            if k >= first_end[g] {
                used_second_pass = true;
            }
            d.new_lectures.push(head.0.clone());
            d.new += n;
            left[g] -= n;
            head.1 -= n;
            take -= n;
            if head.1 == 0 {
                queue.remove(0);
            }
        }
    }
    stranded += left.iter().sum::<u32>();

    // Second pass: every lecture with items gets one revisit day, in book
    // order, spread evenly over its own group's second-pass days.
    for g in 0..exams.len() {
        let lectures: Vec<&LectureProgress> =
            planned.iter().filter(|(l, lg)| *lg == g && l.total > 0).map(|(l, _)| *l).collect();
        let revisit_days: Vec<usize> = learn
            .iter()
            .filter(|&&s| days[study[s]].focus == Focus::Revisit && group_of(days[study[s]].day) == g)
            .copied()
            .collect();
        if revisit_days.is_empty() {
            continue;
        }
        for (n, l) in lectures.iter().enumerate() {
            let at = n * revisit_days.len() / lectures.len();
            days[study[revisit_days[at]]].revisit.push(l.id.clone());
        }
    }

    for (s, &i) in study.iter().enumerate() {
        days[i].reviews = load[s];
    }
    Built { days, learn_days: learn.len(), left_over: stranded, used_second_pass }
}

fn second_pass_days(learn_days: usize) -> usize {
    if learn_days == 0 {
        return 0;
    }
    let share = (learn_days as f32 * SECOND_PASS_SHARE).ceil() as usize;
    // Keep at least one first-pass day.
    share.max(MIN_SECOND_PASS_DAYS.min(learn_days / 2)).min(learn_days - 1)
}

/// How many more study days a week would fit every new item, adding the
/// free weekdays in order (Friday last).
/// More study days first, then a higher review cap (in steps of 50), and
/// only what re-planning shows would actually fit.
fn tight_fix(
    settings: &PlanSettings,
    input: PlanInput,
    planned: &[(&LectureProgress, usize)],
    exams: &[Day],
) -> TightFix {
    let fits = |s: &PlanSettings| build(s, input, planned, exams).left_over == 0;
    let free: Vec<usize> = (0..7).filter(|&w| !settings.weekdays[w]).collect();
    let mut more = settings.clone();
    for (n, w) in free.iter().enumerate() {
        more.weekdays[*w] = true;
        if fits(&more) {
            return TightFix::MoreDays(n as u32 + 1);
        }
    }
    let mut higher = settings.clone();
    let mut cap = (settings.review_cap / 50 + 1) * 50;
    while cap <= MAX_SUGGESTED_CAP {
        higher.review_cap = cap;
        if fits(&higher) {
            return TightFix::HigherCap(cap);
        }
        cap += 50;
    }
    TightFix::HighYield
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> Day {
        Day::from_ymd(y, m, d).unwrap()
    }

    fn lecture(id: &str, total: u32, seen: u32) -> LectureProgress {
        LectureProgress { id: id.into(), total, seen, seen_twice: 0 }
    }

    fn settings(exam: Day) -> PlanSettings {
        PlanSettings { exam: Some(exam), ..PlanSettings::default() }
    }

    #[test]
    fn civil_dates_round_trip() {
        assert_eq!(day(1970, 1, 1), Day(0));
        assert_eq!(day(2000, 3, 1).ymd(), (2000, 3, 1));
        for n in [-800_000, -1, 0, 1, 10_957, 20_000, 20_454, 30_000] {
            let (y, m, d) = Day(n).ymd();
            assert_eq!(Day::from_ymd(y, m, d), Some(Day(n)));
        }
        assert_eq!(Day::from_ymd(2027, 2, 29), None);
        assert_eq!(Day::from_ymd(2028, 2, 29).map(Day::iso).as_deref(), Some("2028-02-29"));
        assert_eq!(Day::parse("2027-01-20"), Some(day(2027, 1, 20)));
        assert_eq!(Day::parse("2027-13-01"), None);
    }

    #[test]
    fn weekdays_start_on_saturday() {
        assert_eq!(day(2026, 10, 31).weekday(), 0); // a Saturday
        assert_eq!(day(2026, 10, 30).weekday(), 6); // a Friday
        assert_eq!(day(2027, 1, 1).weekday(), 6); // a Friday
    }

    #[test]
    fn study_day_rolls_over_at_four() {
        // 2026-10-27 01:30 in Cairo (UTC+2) still counts for the 26th.
        let ms = (day(2026, 10, 26).0 as i64) * 86_400_000 + 23 * 3_600_000 + 30 * 60_000;
        assert_eq!(Day::from_unix_ms(ms, 120, 4), day(2026, 10, 26));
        let ms_after = ms + 3 * 3_600_000; // 04:30 Cairo
        assert_eq!(Day::from_unix_ms(ms_after, 120, 4), day(2026, 10, 27));
    }

    #[test]
    fn no_date_no_plan() {
        let p =
            plan(&PlanSettings::default(), PlanInput { today: Day(0), lectures: &[], review_forecast: &[] });
        assert_eq!(p.status, PlanStatus::NoExamDate);
        assert!(p.days.is_empty());
    }

    #[test]
    fn exam_past_or_today() {
        let today = day(2027, 1, 20);
        let p = plan(&settings(today), PlanInput { today, lectures: &[], review_forecast: &[] });
        assert_eq!(p.status, PlanStatus::ExamDone);
    }

    #[test]
    fn no_weekday_ticked() {
        let mut s = settings(day(2027, 1, 20));
        s.weekdays = [false; 7];
        let p = plan(&s, PlanInput { today: day(2026, 10, 27), lectures: &[], review_forecast: &[] });
        assert_eq!(p.status, PlanStatus::NoStudyDays);
    }

    #[test]
    fn spreads_new_items_and_keeps_the_final_window_free() {
        let today = day(2026, 10, 27);
        let exam = day(2027, 1, 20);
        let lectures: Vec<_> = (1..=20).map(|n| lecture(&format!("hb.L{n:02}"), 60, 0)).collect();
        let p = plan(&settings(exam), PlanInput { today, lectures: &lectures, review_forecast: &[] });
        assert_eq!(p.status, PlanStatus::OnTrack);
        assert_eq!(p.days.len(), today.until(exam) as usize);
        let final_from = exam.plus(-21);
        assert_eq!(p.final_from, Some(final_from));
        let new: u32 = p.days.iter().map(|d| d.new).sum();
        assert_eq!(new, 1200);
        // No new items in the final window or the second pass, nor on Fridays.
        for d in &p.days {
            if d.day >= final_from || d.day.weekday() == 6 || d.focus == Focus::Revisit {
                assert_eq!(d.new, 0, "{d:?}");
            }
            assert!(d.reviews <= 150, "{d:?}");
        }
        // The final window alternates mock and weak topics, starting with a mock.
        let finals: Vec<Focus> = p
            .days
            .iter()
            .filter(|d| d.day >= final_from && d.focus != Focus::Rest)
            .map(|d| d.focus)
            .collect();
        assert_eq!(finals.first(), Some(&Focus::Mock));
        assert!(finals.windows(2).all(|w| w[0] != w[1]));
        // Every lecture gets a revisit, after its own first pass.
        for l in &lectures {
            let revisit = p.days.iter().find(|d| d.revisit.contains(&l.id)).expect("revisit");
            let last_new = p.days.iter().rfind(|d| d.new_lectures.contains(&l.id)).expect("learned");
            assert!(revisit.day > last_new.day, "{}", l.id);
        }
        // Lectures are learned in book order.
        let order: Vec<&String> = p.days.iter().flat_map(|d| &d.new_lectures).collect();
        assert_eq!(order.first().map(|s| s.as_str()), Some("hb.L01"));
        assert_eq!(order.last().map(|s| s.as_str()), Some("hb.L20"));
    }

    #[test]
    fn started_lectures_come_first() {
        let today = day(2026, 10, 27);
        let lectures = [lecture("hb.L01", 50, 0), lecture("hb.L02", 50, 10)];
        let p =
            plan(&settings(day(2027, 1, 20)), PlanInput { today, lectures: &lectures, review_forecast: &[] });
        assert_eq!(p.days.iter().find(|d| d.new > 0).unwrap().new_lectures[0], "hb.L02");
        assert_eq!(p.seen, 10);
    }

    #[test]
    fn heavy_load_says_tight_and_suggests_days() {
        let today = day(2026, 10, 27);
        let mut s = settings(day(2026, 12, 15));
        s.weekdays = [true, false, true, false, true, false, false];
        let lectures = [lecture("hb.L01", 3000, 0)];
        let p = plan(&s, PlanInput { today, lectures: &lectures, review_forecast: &[] });
        let PlanStatus::Tight { left_over, fix } = p.status else { panic!("{:?}", p.status) };
        assert!(left_over > 0);
        if let TightFix::MoreDays(n) = fix {
            assert!((1..=4).contains(&n));
            let mut more = s.clone();
            let free: Vec<usize> = (0..7).filter(|&w| !s.weekdays[w]).collect();
            for w in &free[..n as usize] {
                more.weekdays[*w] = true;
            }
            assert_ne!(
                plan(&more, PlanInput { today, lectures: &lectures, review_forecast: &[] }).status,
                p.status
            );
        }
    }

    #[test]
    fn suggests_a_higher_cap_only_when_it_fits() {
        let today = day(2026, 10, 27);
        let mut s = settings(day(2026, 12, 15));
        s.weekdays = [true; 7];
        s.review_cap = 60;
        let input =
            |l: &[LectureProgress]| plan(&s, PlanInput { today, lectures: l, review_forecast: &[] }).status;
        let some = [lecture("hb.L01", 600, 0)];
        let PlanStatus::Tight { fix: TightFix::HigherCap(cap), .. } = input(&some) else {
            panic!("{:?}", input(&some))
        };
        assert!(cap > 60 && cap <= MAX_SUGGESTED_CAP && cap % 50 == 0);
        let mut raised = s.clone();
        raised.review_cap = cap;
        assert!(!matches!(
            plan(&raised, PlanInput { today, lectures: &some, review_forecast: &[] }).status,
            PlanStatus::Tight { .. }
        ));
        let huge = [lecture("hb.L01", 100_000, 0)];
        assert!(matches!(input(&huge), PlanStatus::Tight { fix: TightFix::HighYield, .. }));
    }

    #[test]
    fn a_cap_past_twice_the_default_is_not_suggested() {
        // #1437: the note offered 700 reviews a day as the fix.
        let today = day(2026, 10, 27);
        let mut s = settings(day(2026, 12, 15));
        s.weekdays = [true; 7];
        let lectures = [lecture("hb.L01", 5_000, 0)];
        let status =
            |s: &PlanSettings| plan(s, PlanInput { today, lectures: &lectures, review_forecast: &[] }).status;
        let fits = |cap: u32| {
            !matches!(status(&PlanSettings { review_cap: cap, ..s.clone() }), PlanStatus::Tight { .. })
        };
        // A cap past the ceiling would fit, the one at the ceiling would not:
        // the case #1437 saw.
        assert!(!fits(MAX_SUGGESTED_CAP));
        assert!((MAX_SUGGESTED_CAP..=MAX_REVIEW_CAP).step_by(50).any(fits));
        assert!(matches!(status(&s), PlanStatus::Tight { fix: TightFix::HighYield, .. }), "{:?}", status(&s));
    }

    #[test]
    fn far_exam_days_are_clamped() {
        let today = day(2026, 10, 27);
        assert!(exam_day_ok(today, day(2027, 1, 20)));
        assert!(!exam_day_ok(today, today));
        assert!(!exam_day_ok(today, day(2207, 1, 20)));
        let lectures = [lecture("hb.L01", 100, 0)];
        let p =
            plan(&settings(day(9999, 1, 1)), PlanInput { today, lectures: &lectures, review_forecast: &[] });
        assert_eq!(p.days.len(), MAX_DAYS_AHEAD as usize);
    }

    #[test]
    fn forecast_reviews_count_against_the_cap() {
        let today = day(2026, 10, 27);
        let lectures = [lecture("hb.L01", 300, 0)];
        let s = settings(day(2027, 1, 20));
        let quiet = plan(&s, PlanInput { today, lectures: &lectures, review_forecast: &[] });
        let busy_forecast = vec![140; 30];
        let busy = plan(&s, PlanInput { today, lectures: &lectures, review_forecast: &busy_forecast });
        let first_new = |p: &Plan| p.days.iter().position(|d| d.new > 0).unwrap();
        assert!(first_new(&busy) >= first_new(&quiet));
        for d in &busy.days {
            assert!(d.reviews <= 150 || d.new == 0, "{d:?}");
        }
    }

    #[test]
    fn rest_day_reviews_roll_to_the_next_study_day() {
        let friday = day(2026, 10, 30);
        let s = settings(day(2027, 1, 20));
        let p = plan(&s, PlanInput { today: friday, lectures: &[], review_forecast: &[20, 5] });
        assert_eq!(p.days[0].focus, Focus::Rest);
        assert_eq!(p.days[1].reviews, 25);
        assert_eq!(p.next_study_day().map(|d| d.day), Some(friday.plus(1)));
    }

    #[test]
    fn inside_the_final_window_only_mocks_and_weak_topics() {
        let exam = day(2027, 1, 20);
        let today = exam.plus(-6);
        let lectures = [lecture("hb.L01", 40, 10)];
        let p = plan(&settings(exam), PlanInput { today, lectures: &lectures, review_forecast: &[] });
        assert_eq!(p.status, PlanStatus::Tight { left_over: 30, fix: TightFix::FinalWindow });
        assert!(p.days.iter().all(|d| matches!(d.focus, Focus::Mock | Focus::WeakTopics | Focus::Rest)));
        let done = [lecture("hb.L01", 40, 40)];
        let p = plan(&settings(exam), PlanInput { today, lectures: &done, review_forecast: &[] });
        assert_eq!(p.status, PlanStatus::FinalWindow);
    }

    #[test]
    fn everything_seen_means_reviews_only() {
        let today = day(2026, 10, 27);
        let lectures = [LectureProgress { id: "hb.L01".into(), total: 40, seen: 40, seen_twice: 40 }];
        let p =
            plan(&settings(day(2027, 1, 20)), PlanInput { today, lectures: &lectures, review_forecast: &[] });
        assert_eq!(p.status, PlanStatus::OnTrack);
        assert!(p.days.iter().all(|d| d.new == 0));
        assert_eq!(p.seen_twice, 40);
    }
    #[test]
    fn each_course_can_have_its_own_exam_day() {
        let today = day(2026, 12, 9);
        let research = day(2027, 1, 4);
        let general = day(2027, 3, 1);
        let mut s = settings(general);
        s.course_exams.insert("res".into(), research);
        assert_eq!(s.exam_for("res.L02.019"), Some(research));
        assert_eq!(s.exam_for("hb.L01"), Some(general));
        let lectures = [
            lecture("hb.L01", 200, 0),
            lecture("hb.L02", 200, 0),
            lecture("res.L01", 60, 0),
            lecture("res.L02", 60, 0),
        ];
        let p = plan(&s, PlanInput { today, lectures: &lectures, review_forecast: &[] });
        assert_eq!(p.status, PlanStatus::OnTrack, "{:?}", p.status);
        assert_eq!(p.days.len(), today.until(general) as usize);
        // The nearest exam first.
        let exams: Vec<(Day, Vec<String>)> = p.exams.iter().map(|g| (g.day, g.courses.clone())).collect();
        assert_eq!(exams, vec![(research, vec!["res".to_string()]), (general, vec!["hb".to_string()])]);
        assert_eq!(p.exams[0].left, 120);
        assert_eq!(p.final_from, Some(research.plus(-21)));
        // Research is learned first, all of it before its own final window.
        let order: Vec<&String> = p.days.iter().flat_map(|d| &d.new_lectures).collect();
        assert_eq!(order.first().map(|s| s.as_str()), Some("res.L01"));
        let last_res = p.days.iter().rfind(|d| d.new_lectures.iter().any(|l| l.starts_with("res."))).unwrap();
        assert!(last_res.day < research.plus(-21), "{last_res:?}");
        // Every new item lands, each course before its own final window.
        let new: u32 = p.days.iter().map(|d| d.new).sum();
        assert_eq!(new, 520);
        for d in &p.days {
            let final_from = d.exam.unwrap().plus(-21);
            if d.day >= final_from {
                assert_eq!(d.new, 0, "{d:?}");
            }
            assert!(d.reviews <= 150, "{d:?}");
        }
        // Each exam has its own final window and its own second pass.
        let focus_on = |d: Day| p.days[today.until(d) as usize].focus;
        assert!(matches!(focus_on(research.plus(-1)), Focus::Mock | Focus::WeakTopics | Focus::Rest));
        assert!(matches!(focus_on(research.plus(1)), Focus::Learn | Focus::Rest));
        for l in &lectures {
            let revisit = p.days.iter().find(|d| d.revisit.contains(&l.id)).expect("revisit");
            assert_eq!(revisit.exam, Some(s.exam_for(&l.id).unwrap()), "{}", l.id);
        }
    }

    #[test]
    fn a_course_exam_alone_is_enough_and_past_ones_drop_out() {
        let lectures = [lecture("hb.L01", 50, 0), lecture("res.L01", 50, 10)];
        let mut s = PlanSettings::default();
        s.course_exams.insert("res".into(), day(2027, 1, 4));
        assert!(s.has_exam());
        // Before the research exam: only research is planned (hb has no day).
        let p = plan(&s, PlanInput { today: day(2026, 12, 9), lectures: &lectures, review_forecast: &[] });
        assert_eq!((p.total, p.seen), (50, 10));
        assert!(p.days.iter().flat_map(|d| &d.new_lectures).all(|l| l == "res.L01"));
        // After it, nothing is left to plan.
        let p = plan(&s, PlanInput { today: day(2027, 1, 5), lectures: &lectures, review_forecast: &[] });
        assert_eq!(p.status, PlanStatus::ExamDone);
        // With a general day too, hepatology carries on after research.
        s.exam = Some(day(2027, 3, 1));
        let p = plan(&s, PlanInput { today: day(2027, 1, 5), lectures: &lectures, review_forecast: &[] });
        assert_eq!(p.status, PlanStatus::OnTrack);
        assert_eq!(p.total, 50);
        assert_eq!(p.exams.len(), 1);
    }

    #[test]
    fn a_crowded_early_exam_says_tight() {
        let today = day(2026, 12, 9);
        let mut s = settings(day(2027, 6, 1));
        s.course_exams.insert("res".into(), day(2027, 1, 10));
        let lectures = [lecture("res.L01", 2_000, 0), lecture("hb.L01", 100, 0)];
        let p = plan(&s, PlanInput { today, lectures: &lectures, review_forecast: &[] });
        let PlanStatus::Tight { left_over, .. } = p.status else { panic!("{:?}", p.status) };
        assert!(left_over > 0 && left_over < 2_000);
        // The later course still gets all its items.
        let hb: u32 =
            p.days.iter().filter(|d| d.new_lectures.iter().any(|l| l == "hb.L01")).map(|d| d.new).sum();
        assert!(hb >= 100);
    }

    #[test]
    fn plans_saved_before_course_exams_still_load() {
        let old = r#"{"daily_minutes":60,"exam":20838,"weekdays":[true,true,true,true,true,true,false],"review_cap":150,"final_days":10}"#;
        let s: PlanSettings = serde_json::from_str(old).unwrap();
        assert!(s.course_exams.is_empty());
        assert!(serde_json::to_string(&s).unwrap().contains("\"course_exams\":{}"));
    }
}
