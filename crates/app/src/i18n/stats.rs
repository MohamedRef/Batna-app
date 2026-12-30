pub const TAB_PROGRESS: &str = "تقدّمي";
pub const TAB_MISTAKES: &str = "الغلطات";
pub const TAB_PLAN: &str = "خطة الامتحان";
pub const TABS_LABEL: &str = "أقسام التقدّم";

pub const SUMMARY: &str = "لحد النهارده";
pub const SEEN: &str = "شفتها";
pub const SEEN_TWICE: &str = "شفتها مرتين";
pub const APPROVED: &str = "وافقت عليها";
pub const OF: &str = "من";
pub const NOTHING_YET: &str = "لسه ما ذاكرتش حاجة هنا. أول جلسة هتملا الأرقام دي.";

pub const COL_SEEN: &str = "اتشافت";
pub const COL_RETENTION: &str = "بتفتكر";
pub const COL_MCQ: &str = "MCQ صح";
pub const COL_APPROVED: &str = "متراجعة";
pub const NO_DATA: &str = "—";
pub const TOPICS: &str = "المواضيع";
pub const UNTAGGED: &str = "من غير موضوع";

pub const WEAK_TITLE: &str = "أضعف 3 مواضيع دلوقتي";
/// `WEAK_TITLE` while fewer than three topics can be told apart.
pub fn weak_title(n: usize) -> String {
    match n {
        1 => "أضعف موضوع دلوقتي".to_owned(),
        2 => "أضعف موضوعين دلوقتي".to_owned(),
        _ => WEAK_TITLE.to_owned(),
    }
}
pub const WEAK_EMPTY: &str = "لسه بدري نحكم. بعد كام مراجعة هنعرف إيه اللي محتاج شغل زيادة.";
pub const WEAK_START: &str = "ذاكر دول";

pub const MISTAKES_TITLE: &str = "اللي غلطت فيه آخر 14 يوم";
pub const MISTAKES_EMPTY: &str = "مفيش غلطات مفتوحة. كمّل كده.";
pub const MISTAKES_START: &str = "جلسة من الغلطات";
pub const MISSED: &str = "غلطت";

pub const SESSION_COUNT: &str = "في الجلسة";
pub const STUDY_HINT: &str = "افتح المراجعة";
pub const APPROVED_HINT: &str = "علاماتك وتصديرها في الإعدادات";
pub const TOPIC_HINT: &str = "ذاكر الموضوع ده لوحده";
pub const OPEN_LECTURE: &str = "افتح المحاضرة";
pub const MISTAKE_HINT: &str = "جرّب السؤال ده تاني";
pub const MISTAKES_TOPIC_HINT: &str = "جرّب أخطاء الموضوع ده";
pub const DEMO: &str = "أرقام تجريبية للعرض بس، مش مذاكرتك.";

// The 2026-10-29 redesign: a period switch with retention, activity and a next step.
pub const HEAD: &str = "تقدّم له معنى";
pub const PERIOD_LABEL: &str = "الفترة";
// Rolling windows, not calendar weeks: named as «وقتي» names them (UX-7).
pub const WEEK: &str = "آخر 7 أيام";
pub const MONTH: &str = "آخر 30 يوم";
pub const RECALL: &str = "تذكّر المعلومات";
pub const RECALL_SUB: &str = "من الأسئلة اللي رجعتلك بعد يوم أو أكتر.";
pub const RECALL_NONE: &str = "لسه مفيش أسئلة رجعتلك تاني في الفترة دي.";
pub const RECALL_HINT: &str = "شوف اللي غلطت فيه";
/// The window before this one ("السبع أيام اللي قبلهم"), as on «وقتي».
fn before(week: bool) -> &'static str {
    if week {
        "السبع أيام اللي قبلهم"
    } else {
        "التلاتين يوم اللي قبلهم"
    }
}
pub fn better(week: bool, pts: u32) -> String {
    format!("أحسن من {} بـ {pts}%", before(week))
}
pub fn worse(week: bool, pts: u32) -> String {
    format!("أقل من {} بـ {pts}%، عادي يحصل", before(week))
}
pub fn same(week: bool) -> String {
    format!("زي {} تقريبًا", before(week))
}
pub const ACTIVITY: &str = "جلساتك على مدار الفترة";
pub const ACTIVITY_UNIT: &str = "دقيقة / يوم";
pub const TIME_HINT: &str = "افتح وقتي: الأيام والساعات والمقررات";
pub const ACTIVITY_EMPTY: &str = "مفيش مذاكرة متسجّلة في الفترة دي لسه.";
/// The labels under the period's big numbers: the bare noun agrees
/// with the number ("1 يوم ذاكرت فيه", "5 أيام ذاكرت فيهم", "5 دقايق").
pub fn days_studied(n: u32) -> String {
    use super::count::{DAY, word};
    format!("{} ذاكرت {}", word(n, &DAY), if n == 1 { "فيه" } else { "فيهم" })
}
pub fn minutes(n: u32) -> String {
    use super::count::{MINUTE, word};
    format!("{} تركيز", word(n, &MINUTE))
}
pub fn answers(n: u32) -> String {
    use super::count::{ITEM, word};
    format!("{} {}", word(n, &ITEM), if n == 1 { "جاوبته" } else { "جاوبتهم" })
}
pub const MONTH_START: &str = "من 30 يوم";
pub const TODAY: &str = "النهارده";
pub fn day_bar(minutes: u32, answers: u32) -> String {
    use super::count::{ANSWER, MINUTE, count};
    format!("{}، {}", count(minutes, &MINUTE), count(answers, &ANSWER))
}
pub const NEXT_STEP: &str = "خطوة تفيدك دلوقتي";
