// Date and activity labels for the study calendar.
pub const TITLE: &str = "تقويم المذاكرة";
pub const PREVIOUS: &str = "الشهر اللي فات";
pub const NEXT: &str = "الشهر الجاي";
pub const PREVIOUS_WEEK: &str = "الأسبوع اللي فات";
pub const NEXT_WEEK: &str = "الأسبوع الجاي";
pub const TODAY: &str = "النهارده";
pub const PLANNED: &str = "مخطط";
pub const COMPLETED: &str = "اتعمل";
pub const EXAM: &str = "الامتحان";
pub const EXAM_DAY: &str = " · يوم الامتحان";
pub const ASSIGNED: &str = "الدروس المقررة";
pub const FINISHED: &str = "الدروس اللي خلصت";

pub fn cell(date: &str, phase: &str, assigned: usize, done: usize, reviewed: u32) -> String {
    let focus = if phase.is_empty() { String::new() } else { format!(" · {phase}") };
    format!("{date}{focus} · {assigned} دروس مقررة · {done} دروس خلصت · {reviewed} إجابات")
}

pub fn practice(minutes: u32, reviews: u32) -> String {
    format!("{minutes} د للمراجعة وحل الأسئلة · {reviews} مراجعة متوقعة")
}

pub fn actual(done: usize, answers: u32) -> String {
    format!("{done} دروس خلصت · {answers} إجابات متسجّلة")
}

pub fn over_budget(minutes: u32) -> String {
    format!("الخطة محتاجة {minutes} دقيقة إضافية للدروس قبل أيام المراجعة.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_labels_read_as_sentences() {
        assert_eq!(cell("2027-01-20", "", 2, 1, 30), "2027-01-20 · 2 دروس مقررة · 1 دروس خلصت · 30 إجابات");
        assert!(cell("2027-01-20", "مراجعة", 0, 0, 0).starts_with("2027-01-20 · مراجعة · "));
        assert_eq!(practice(40, 12), "40 د للمراجعة وحل الأسئلة · 12 مراجعة متوقعة");
        assert_eq!(actual(3, 25), "3 دروس خلصت · 25 إجابات متسجّلة");
        assert!(over_budget(90).contains("90 دقيقة"));
    }
}
