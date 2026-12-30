//! The planner tab as drawn (Dioxus SSR), and the setup card's checks.

use super::*;
use batna_core::content::Lecture;
use batna_core::review::{Grade, Origin, ReviewEvent};
use batna_core::stats::Clock;

const DAY_MS: i64 = 86_400_000;
/// Midday on a fixed day, so every run sees the same plan.
const NOW_MS: i64 = 20_400 * DAY_MS + 12 * 3_600_000;

fn clock() -> Clock {
    Clock { now_ms: NOW_MS, zone: batna_core::zone::Zone::fixed(0), rollover_hour: 4 }
}

fn today() -> Day {
    clock().today()
}

fn lectures(n: usize) -> Vec<Lecture> {
    let lib = crate::content::Library::get();
    lib.index.lectures.iter().filter_map(|e| lib.lectures.get(&e.id).cloned()).take(n).collect()
}

/// Three lectures, with a few answers over the last days.
fn data(n: usize) -> StudyData {
    let lectures = lectures(n);
    let mut events = Vec::new();
    for (i, item) in lectures[0].items.iter().take(4).enumerate() {
        events.push(ReviewEvent {
            confidence: None,
            reason: None,
            item_id: item.id.clone(),
            grade: Grade::Good,
            origin: Origin::Review,
            at_ms: NOW_MS - (i as i64 + 1) * DAY_MS,
            took_ms: 5000,
        });
    }
    StudyData {
        lectures: lectures.into(),
        events,
        history: None,
        marks: Default::default(),
        forecast: Some(vec![3, 5, 0, 8]),
        clock: clock(),
        demo: false,
    }
}

#[derive(Props, Clone, PartialEq)]
struct Case {
    settings: PlanSettings,
    n: usize,
}

fn root(case: Case) -> Element {
    use_hook(|| *SETTINGS.write() = case.settings.clone());
    let data = use_hook(|| Rc::new(data(case.n)));
    rsx! {
        crate::browser_fixture::Shell { screen: crate::Screen::Stats, focus: false,
            Planner { data }
        }
    }
}

fn render(settings: PlanSettings, n: usize) -> String {
    crate::store::use_memory_store();
    let mut dom = VirtualDom::new_with_props(root, Case { settings, n });
    dom.rebuild_in_place();
    dioxus::ssr::render(&dom)
}

fn exam_in(days: i32) -> PlanSettings {
    PlanSettings { exam: Some(today().plus(days)), ..PlanSettings::default() }
}

#[test]
fn without_an_exam_day_the_planner_asks_for_one() {
    let page = render(PlanSettings::default(), 3);
    for text in [tx::SETUP_TITLE, tx::EXAM_DAY, tx::DAYS_LABEL, tx::CAP_LABEL, tx::SAVE] {
        assert!(page.contains(text), "missing {text}: {page}");
    }
    for name in tx::WEEKDAYS {
        assert!(page.contains(name), "{name}");
    }
    // Saturday to Thursday on, Friday off.
    assert_eq!(page.matches("aria-pressed=\"true\"").count(), 6, "{page}");
    assert_eq!(page.matches("aria-pressed=\"false\"").count(), 1);
    assert!(page.contains(&format!("min=\"{}\"", Day::iso(today().plus(1)))), "{page}");
    assert!(!page.contains(tx::CANCEL), "nothing to go back to: {page}");
    assert!(!page.contains(tx::EDIT));
}

#[test]
fn with_two_exam_days_the_heading_names_the_nearest_exam() {
    let mut settings = exam_in(60);
    let first = crate::content::Library::get().index.lectures[0].id.clone();
    let course = batna_core::program::course_of(&first).to_owned();
    settings.course_exams.insert(course, today().plus(20));
    let page = render(settings, 3);
    // «امتحان دم: …», never «الامتحان دم: …».
    assert!(page.contains("<h2>امتحان \u{2068}"), "{page}");
    assert!(!page.contains(&format!("<h2>{} ", tx::EXAM_ON)), "{page}");
}

#[test]
fn a_plan_shows_the_exam_today_the_load_the_pace_and_the_days_ahead() {
    let settings = exam_in(60);
    let page = render(settings.clone(), 3);
    let exam = settings.exam.unwrap();
    assert!(page.contains(&format!("{}: {}", tx::EXAM_ON, long_date(exam))), "{page}");
    for text in [
        tx::TODAY,
        tx::LOAD_TITLE,
        tx::LOAD_KEY_CAP,
        tx::PACE_TITLE,
        tx::PACE_KEY_PLAN,
        tx::PROGRESS,
        tx::FIRST_PASS,
        tx::SECOND_PASS,
        tx::WEEK,
        tx::ALL_DAYS,
        tx::EDIT,
        tx::FINAL_FROM,
    ] {
        assert!(page.contains(text), "missing {text}: {page}");
    }
    assert!(page.contains(&format!("{} ({})", tx::LOAD_KEY_CAP, settings.review_cap)), "{page}");
    assert!(page.matches("<svg").count() >= 2, "the two charts: {page}");
    // Three lectures fit easily in sixty days.
    assert!(page.contains(tx::ON_TRACK) || page.contains(tx::SNUG), "{page}");
    assert!(page.contains(tx::PACE_DONE_ON), "{page}");
    // A study day with new items names its lectures and opens the first.
    let lib = crate::content::Library::get();
    assert!(page.contains(lib.title(&lectures(1)[0].lecture)), "{page}");
    assert!(page.contains(tx::DAY_HINT));
    // The first-pass bar counts what was seen.
    assert!(page.contains(&format!("{}/", 4)) || page.contains("4 "), "{page}");
}

#[test]
fn a_day_off_today_points_to_the_next_study_day() {
    let mut settings = exam_in(30);
    let mut weekdays = [false; 7];
    weekdays[today().plus(1).weekday()] = true;
    settings.weekdays = weekdays;
    let page = render(settings, 3);
    assert!(page.contains(tx::REST_TODAY), "{page}");
    assert!(page.contains(tx::FOCUS_REST), "the week lists rest days: {page}");
}

#[test]
fn too_much_for_the_days_left_says_how_to_fix_it() {
    let page = render(exam_in(14), 40);
    assert!(page.contains(tx::TIGHT), "{page}");
    assert!(page.contains("class=\"note\""), "a tight plan is a note: {page}");
}

#[test]
fn inside_the_final_days_new_work_left_points_to_high_yield() {
    let page = render(exam_in(5), 3);
    assert!(page.contains(tx::TIGHT_FINAL), "{page}");
    assert!(page.contains(tx::FOCUS_MOCK) || page.contains(tx::FOCUS_WEAK), "{page}");
}

#[test]
fn the_setup_checks_the_day_the_weekdays_and_the_cap() {
    let old = PlanSettings::default();
    let all = [true; 7];
    let t = today();
    assert_eq!(edited(&old, t, "", &[], all, 100), Err(tx::PICK_DAY));
    assert_eq!(edited(&old, t, "not a date", &[], all, 100), Err(tx::PICK_DAY));
    assert_eq!(edited(&old, t, &t.iso(), &[], all, 100), Err(tx::PICK_DAY), "today is too soon");
    assert_eq!(
        edited(&old, t, &t.plus(plan::MAX_DAYS_AHEAD + 1).iso(), &[], all, 100),
        Err(tx::PICK_DAY_FAR)
    );
    assert_eq!(edited(&old, t, &t.plus(30).iso(), &[], [false; 7], 100), Err(tx::PICK_WEEKDAY));

    let ok = edited(&old, t, &t.plus(30).iso(), &[], all, 5).unwrap();
    assert_eq!(ok.exam, Some(t.plus(30)));
    assert_eq!(ok.weekdays, all);
    assert_eq!(ok.review_cap, 30, "a cap below 30 is raised");
    assert_eq!(ok.final_days, old.final_days, "the rest is kept");
    assert_eq!(
        edited(&old, t, &t.plus(30).iso(), &[], all, 50_000).unwrap().review_cap,
        plan::MAX_REVIEW_CAP
    );
}

#[test]
fn the_setup_takes_a_day_per_course() {
    let t = today();
    let all = [true; 7];
    let mut old = PlanSettings::default();
    old.course_exams.insert("hb".into(), t.plus(-3)); // an exam already past
    let dates = |res: Day| vec![("res".to_string(), res.iso()), ("hb".to_string(), t.plus(-3).iso())];
    // A course day alone is enough; a past day he didn't change is kept.
    let ok = edited(&old, t, "", &dates(t.plus(26)), all, 150).unwrap();
    assert_eq!(ok.exam, None);
    assert_eq!(ok.course_exams.get("res"), Some(&t.plus(26)));
    assert_eq!(ok.course_exams.get("hb"), Some(&t.plus(-3)));
    // A new course day must be ahead; an empty one takes the general day.
    assert_eq!(edited(&old, t, "", &dates(t.plus(-1)), all, 150), Err(tx::PICK_DAY));
    let blank = vec![("res".to_string(), String::new())];
    let ok = edited(&old, t, &t.plus(60).iso(), &blank, all, 150).unwrap();
    assert!(!ok.course_exams.contains_key("res"));
    assert_eq!(ok.exam_for("res.L01"), Some(t.plus(60)));
    assert_eq!(ok.course_exams.get("hb"), Some(&t.plus(-3)), "a course the card didn't list keeps its day");
    assert_eq!(edited(&PlanSettings::default(), t, "", &blank, all, 150), Err(tx::PICK_DAY));
    // A course day the card never listed (synced while it was open) stays.
    let mut synced = PlanSettings::default();
    synced.course_exams.insert("hem".into(), t.plus(40));
    let ok = edited(&synced, t, "", &blank, all, 150).unwrap();
    assert_eq!(ok.course_exams.get("hem"), Some(&t.plus(40)));
}

#[test]
fn an_older_plan_gets_the_known_research_day() {
    let old = serde_json::json!({"daily_minutes": 60, "exam": null, "weekdays": [true, true, true, true, true, true, true], "review_cap": 150, "final_days": 10});
    let s = seeded(Some(old), None);
    assert_eq!(s.course_exams.get("res"), Day::from_ymd(2027, 1, 4).as_ref());
    // Once he has saved course days (even none), his choice stands.
    let mine = serde_json::to_value(PlanSettings::default()).unwrap();
    assert!(seeded(Some(mine), None).course_exams.is_empty());
}

#[test]
fn a_device_with_no_plan_yet_still_asks_for_the_exam_day() {
    let fresh = seeded(None, None);
    assert!(fresh.course_exams.is_empty());
    assert!(!fresh.has_exam(), "the setup card shows");
}

#[test]
fn a_plan_an_older_build_saved_gets_back_the_course_days_this_device_saw() {
    // A hem day he set here, then a Mac on an older build re-saved the plan without course days.
    let hem = Day::from_ymd(2027, 3, 1).unwrap();
    let seen: std::collections::BTreeMap<String, Day> = [("hem".to_string(), hem)].into();
    let old = serde_json::json!({"daily_minutes": 90, "exam": null, "weekdays": [true, true, true, true, true, true, true], "review_cap": 150, "final_days": 10});
    let s = seeded(Some(old), Some(seen.clone()));
    assert_eq!(s.daily_minutes, 90, "the older build's own edit stands");
    assert_eq!(s.course_exams, seen);
    // A plan that carries course days is never overridden by what was seen.
    let current = serde_json::to_value(PlanSettings::default()).unwrap();
    assert!(seeded(Some(current), Some(seen)).course_exams.is_empty());
}

#[test]
fn the_course_days_seen_are_kept_on_this_device() {
    crate::store::use_memory_store();
    let mut mine = PlanSettings::default();
    mine.course_exams.insert("hem".into(), Day::from_ymd(2027, 3, 1).unwrap());
    crate::store::shared().put_setting(KEY, &mine).unwrap();
    assert_eq!(stored(), mine);
    let seen: Option<std::collections::BTreeMap<String, Day>> =
        crate::store::shared().local_setting(SEEN_COURSE_EXAMS);
    assert_eq!(seen.as_ref(), Some(&mine.course_exams));
    // An older build drops the field: this device keeps the hem day.
    let mut old = serde_json::to_value(&mine).unwrap();
    old.as_object_mut().unwrap().remove("course_exams");
    crate::store::shared().put_setting(KEY, &old).unwrap();
    assert_eq!(stored().course_exams, mine.course_exams);
}

#[test]
fn a_session_without_an_exam_follows_the_review_settings() {
    crate::store::use_memory_store();
    fn app() -> Element {
        crate::store::use_provide_review();
        let review = use_context::<crate::store::Review>();
        let backend = review.backend.borrow();
        let now = crate::store::now_ms();
        // No exam day: the settings' own daily cap.
        *SETTINGS.write() = PlanSettings::default();
        assert_eq!(new_left_today(&*backend, now), backend.new_left_today(now));
        assert!(target_for(&*backend, PlanSettings::default()).is_none());
        // With one: the plan's share for today, cached until something changes.
        let settings =
            PlanSettings { exam: Some(Day::from_unix_ms(now, 0, 4).plus(90)), ..PlanSettings::default() };
        *SETTINGS.write() = settings.clone();
        let target = target_now(&*backend).expect("a plan for today");
        assert_eq!(target.exam, settings.exam.unwrap());
        assert_eq!(new_left_today(&*backend, now), target.new_left() as usize);
        assert_eq!(target_for(&*backend, settings), Some(target), "the cached answer");
        rsx! { "ok" }
    }
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    assert_eq!(dioxus::ssr::render(&dom), "ok");
}

#[test]
fn days_list_their_lectures_and_reviews() {
    let lib = crate::content::Library::get();
    let ids: Vec<String> = lectures(2).iter().map(|l| l.lecture.clone()).collect();
    let d = DayPlan {
        day: today(),
        focus: Focus::Learn,
        new: 12,
        new_lectures: vec![ids[0].clone()],
        revisit: vec![ids[1].clone()],
        reviews: 3,
        exam: None,
    };
    let html = dioxus::ssr::render_element(rsx! { DayDetail { d } });
    assert!(html.contains(&format!("12 {} {}", tx::NEW_ITEMS, tx::FROM)), "{html}");
    assert!(html.contains(lib.title(&ids[0])) && html.contains(lib.title(&ids[1])), "{html}");
    assert!(html.contains(tx::REVISIT) && html.contains(tx::APPROX), "{html}");
    for f in [Focus::Learn, Focus::Revisit, Focus::Mock, Focus::WeakTopics, Focus::Rest] {
        assert!(!focus_label(f).is_empty());
    }
    assert_ne!(focus_label(Focus::Mock), focus_label(Focus::WeakTopics));
}

thread_local! {
    static SEEN: std::cell::Cell<Option<crate::Ui>> = const { std::cell::Cell::new(None) };
}

#[component]
fn Spy() -> Element {
    SEEN.set(Some(use_context::<crate::Ui>()));
    rsx! {}
}

fn pressable(settings: PlanSettings, n: usize) -> crate::tap_dom::TestDom {
    fn app(case: Case) -> Element {
        use_hook(|| *SETTINGS.write() = case.settings.clone());
        let data = use_hook(|| Rc::new(data(case.n)));
        rsx! {
            crate::browser_fixture::Shell { screen: crate::Screen::Stats, focus: false,
                Spy {}
                Planner { data }
            }
        }
    }
    crate::store::use_memory_store();
    crate::tap_dom::TestDom::new(VirtualDom::new_with_props(app, Case { settings, n }))
}

/// Tests that save plan settings to the shared test store take turns.
static SAVING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn screen(t: &crate::tap_dom::TestDom) -> crate::Screen {
    t.with(|| *SEEN.get().unwrap().screen.peek())
}

#[test]
fn the_setup_card_saves_a_plan_or_says_what_is_missing() {
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = pressable(PlanSettings::default(), 3);
    t.click(tx::SAVE);
    assert!(t.html().contains(tx::PICK_DAY) && t.html().contains("role=\"alert\""), "{}", t.html());
    let day = today().plus(40).iso();
    t.input("type=\"date\"", &day);
    assert!(!t.html().contains("role=\"alert\""), "typing clears the error");
    // Every weekday off: at least one is needed.
    for name in tx::WEEKDAYS {
        if t.html().contains(&format!("aria-pressed=\"true\">{name}")) {
            t.click(name);
        }
    }
    assert_eq!(t.html().matches("aria-pressed=\"true\"").count(), 0, "{}", t.html());
    t.click(tx::SAVE);
    assert!(t.html().contains(tx::PICK_WEEKDAY), "{}", t.html());
    t.click(tx::WEEKDAYS[0]);
    t.input("type=\"number\"", "not a number");
    t.input("type=\"number\"", "150");
    t.click(tx::SAVE);
    let saved = t.with(|| SETTINGS.peek().clone());
    assert_eq!(saved.exam, Some(today().plus(40)));
    assert_eq!(saved.review_cap, 150);
    assert_eq!(saved.weekdays.iter().filter(|d| **d).count(), 1);
    assert!(t.html().contains(tx::EDIT), "the plan replaces the setup: {}", t.html());

    // Edit opens the setup with Cancel; Cancel goes back unchanged.
    t.click(tx::EDIT);
    assert!(t.html().contains(tx::CANCEL) && t.html().contains(&format!("value=\"{day}\"")), "{}", t.html());
    t.click(tx::CANCEL);
    assert!(t.html().contains(tx::EDIT));
    // What was saved comes back after a sync.
    t.with(|| {
        *SETTINGS.write() = PlanSettings::default();
        reload();
        assert_eq!(*SETTINGS.peek(), saved);
        // Leave the shared test store as other tests expect it.
        save(&PlanSettings::default());
    });
}

#[test]
fn the_plans_buttons_start_a_session_or_open_what_they_show() {
    let mut t = pressable(exam_in(60), 3);
    t.click(tx::REVIEWS);
    assert_eq!(screen(&t), crate::Screen::Study, "today's reviews");
    assert!(t.with(|| crate::study::START.peek().as_ref().is_some_and(|s| s.lectures.is_none())));
    t.with(|| SEEN.get().unwrap().screen.set(crate::Screen::Stats));
    if t.html().contains(&format!("<span class=\"big-label\">{}", tx::NEW_ITEMS)) {
        t.click(&format!("<span class=\"big-label\">{}", tx::NEW_ITEMS));
        assert!(t.with(|| crate::study::START.peek().as_ref().is_some_and(|s| s.lectures.is_some())));
    }
    t.click(tx::PROGRESS_HINT);
    assert_eq!(screen(&t), crate::Screen::Stats);
    t.click(tx::DAY_HINT);
    assert!(t.with(crate::lecture::is_open), "a day opens its first lecture");
    t.with(crate::lecture::close_all);
}

#[test]
fn the_plan_spreads_new_items_of_the_courses_he_takes_now_only() {
    let lib = crate::content::Library::get();
    let hb = lib.lectures.get("hb.L01").cloned().expect("hb.L01");
    let dm = lib.lectures.get("dm.L01").cloned().expect("dm.L01");
    let data = StudyData { lectures: vec![hb.clone(), dm.clone()].into(), ..data(1) };
    let p = plan_for(&data, &exam_in(200));
    // Hepatology is a semester-1 course; Diabetes waits for its own semester.
    assert_eq!(
        p.total,
        hb.items.iter().filter(|i| i.status != batna_core::content::Status::Rejected).count() as u32
    );
    assert!(p.days.iter().flat_map(|d| &d.new_lectures).all(|l| l == "hb.L01"));
}

#[test]
fn the_daily_goal_can_be_set_without_an_exam_day() {
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = pressable(PlanSettings::default(), 3);
    assert!(t.html().contains(tx::GOAL_LABEL) && t.html().contains(tx::SETUP_TITLE), "{}", t.html());
    let before = t.with(|| SETTINGS.peek().daily_minutes);
    t.click(tx::GOAL_LABEL);
    t.click_nth("study-agenda-option\"", 0);
    let after = t.with(|| SETTINGS.peek().daily_minutes);
    assert_ne!(after, before, "the goal is saved: {}", t.html());
    assert!(!t.with(|| SETTINGS.peek().has_exam()), "no exam day needed");
    t.with(|| save(&PlanSettings::default()));
}

#[test]
fn the_lesson_agenda_switches_days_saves_the_daily_time() {
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = pressable(exam_in(60), 3);
    assert!(t.html().contains("واجب الدروس"), "{}", t.html());
    let days = plan_for(&data(3), &exam_in(60)).days;
    assert!(days.len() > 1, "a 60-day plan has more than one day");

    // The plan-day picker opens and selects the second day.
    t.click("يوم الخطة");
    assert!(t.html().contains("study-agenda-option\""), "{}", t.html());
    t.click_nth("study-agenda-option\"", 1);
    assert!(!t.html().contains("study-agenda-option\""), "picking closes the list");
    assert!(!t.html().contains("<strong><bdi>النهارده · "), "the picker now shows another day: {}", t.html());

    // The daily-time picker saves the new minutes.
    let before = t.with(|| SETTINGS.peek().daily_minutes);
    t.click(tx::GOAL_LABEL);
    let options = t.html().matches("study-agenda-option\"").count();
    assert!(options > 1, "{}", t.html());
    t.click_nth("study-agenda-option\"", options - 1);
    if t.with(|| SETTINGS.peek().daily_minutes) == before {
        t.click(tx::GOAL_LABEL);
        t.click_nth("study-agenda-option\"", 0);
    }
    let after = t.with(|| SETTINGS.peek().daily_minutes);
    assert_ne!(after, before, "a new daily time is saved");
    assert!((5..=720).contains(&after));
    t.with(|| save(&PlanSettings::default()));
}

#[test]
fn a_lesson_quiz_starts_or_says_there_are_no_questions_yet() {
    let mut t = pressable(exam_in(60), 3);
    // Find a day with assigned lessons.
    let days = plan_for(&data(3), &exam_in(60)).days.len();
    let mut day = 0;
    while !t.html().contains("study-lesson-test") && day + 1 < days.min(8) {
        day += 1;
        t.click("يوم الخطة");
        t.click_nth("study-agenda-option\"", day);
    }
    if !t.html().contains("study-lesson-test") {
        return; // no lesson content embedded
    }
    t.click("study-lesson-test");
    let opened = screen(&t) == crate::Screen::Bank;
    let told = t.html().contains("مفيش أسئلة اختيار من متعدد مرتبطة بدرس");
    assert!(opened || told, "the quiz opens or says why not: {}", t.html());

    t.with(|| SEEN.get().unwrap().screen.set(crate::Screen::Stats));
    t.click("study-lesson-open");
    assert_eq!(screen(&t), crate::Screen::Learn, "a lesson card opens the lesson");
}

#[test]
fn today_lists_its_lessons_and_links_to_the_whole_plan() {
    #[derive(Props, Clone, PartialEq)]
    struct P {
        plan: Plan,
    }
    fn app(p: P) -> Element {
        let lessons = super::use_today_lesson_plan(Some(&p.plan));
        rsx! {
            crate::browser_fixture::Shell { screen: crate::Screen::Today, focus: false,
                Spy {}
                super::TodayLessons { summary: lessons.summary, items: lessons.items }
            }
        }
    }
    crate::store::use_memory_store();
    let plan = plan_for(&data(3), &exam_in(60));
    let mut t = crate::tap_dom::TestDom::new(VirtualDom::new_with_props(app, P { plan }));
    if !t.html().contains("td-lesson-plan") {
        return; // today has no new lessons with this content
    }
    let html = t.html();
    assert!(html.contains(crate::i18n::lesson_cards::TODAY), "{html}");
    t.click(crate::i18n::lesson_cards::PLAN);
    assert_eq!(screen(&t), crate::Screen::Stats, "the whole plan lives in Progress");
    t.click("study-lesson-open");
    assert_eq!(screen(&t), crate::Screen::Learn);
}

#[test]
fn selected_date_opens_the_named_course_and_the_exact_lesson() {
    fn app() -> Element {
        use_hook(|| *SETTINGS.write() = exam_in(60));
        let snapshot = use_hook(|| Rc::new(data(3)));
        rsx! { crate::browser_fixture::Shell { screen: crate::Screen::Stats, focus: false,
            Spy {} LessonCalendar { data: snapshot }
        } }
    }
    crate::store::use_thread_store();
    let mut dom = crate::tap_dom::TestDom::new(VirtualDom::new(app));
    let html = dom.html();
    assert!(html.contains("study-calendar-subject-open"));
    dom.click("study-calendar-subject-open");
    let course = dom.with(crate::courses::focus::current).expect("named course selected");
    assert_eq!(screen(&dom), crate::Screen::Learn);
    assert!(dom.with(|| crate::learn::OPEN.peek().is_none()));
    dom.click("class=\"study-calendar-lesson\"");
    let id = dom.with(|| crate::learn::OPEN.peek().clone()).expect("lesson player opened");
    assert_eq!(batna_core::program::course_of(&id), course);
    let (_, lesson) = crate::content::Library::get().all_lessons().find(|(_, l)| l.id == id).unwrap();
    assert!(html.contains(&lesson.title));
}
