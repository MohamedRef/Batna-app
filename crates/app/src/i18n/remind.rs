pub const TITLE: &str = "باطنة";
pub const SECTION: &str = "التذكير";
pub const SECTION_SUB: &str = "تذكير هادي بمراجعة اليوم";
/// Android's notification channel, as Settings › Notifications lists it.
pub const CHANNEL: &str = "تذكير المذاكرة";
pub const CHANNEL_ABOUT: &str = "تذكير هادي بمراجعة اليوم";
pub const PHONE_ONLY: &str = "التذكير بيرن من تطبيق باطنة المتثبّت على الموبايل أو الماك، مش من نسخة التطوير.";
/// The web app: a browser tab can't ring when it is closed.
pub const WEB_ONLY: &str =
    "المتصفح مش بيرن بالتذكير. التذكير بيرن من تطبيق باطنة على الموبايل أو الماك، وتظبطه من هناك.";
pub const MAC_HINT: &str =
    "على الماك الإشعار بيظهر حتى لو باطنة مقفولة. لو ما ظهرش، اسمح لباطنة من إعدادات النظام › الإشعارات.";
pub const DAILY: &str = "تذكير المذاكرة اليومي";
pub const ON: &str = "شغّال";
pub const OFF: &str = "مقفول";
pub const TIMES: &str = "المواعيد";
pub const TIME: &str = "معاد التذكير";
pub const ADD: &str = "زوّد معاد";
pub const REMOVE: &str = "شيل";
/// The remove button read aloud: "شيل معاد 19:00".
pub fn remove_time(hhmm: &str) -> String {
    format!("شيل معاد {hhmm}")
}
pub const HERE: &str = "يرن على الجهاز ده";
pub const BLOCKED: &str = "الإشعارات مقفولة لباطنة، فالتذكير مش هيظهر.";
pub const ALLOW: &str = "اسمح بالإشعارات";
pub const OPEN_NOTIFICATIONS: &str = "افتح إعدادات الإشعارات";
pub const BATTERY: &str = "لو التذكير ما رنّش، خلّي البطارية لباطنة «من غير قيود» عشان الموبايل ما ينيّمهاش.";
pub const OPEN_APP: &str = "افتح إعدادات التطبيق";

/// The reminder line, with the reviews due that day when known.
pub fn text(due: Option<u32>) -> String {
    match due {
        Some(0) | None => "وقت جلسة قصيرة. كارت واحد أحسن من مفيش.".into(),
        Some(1) => "عندك مراجعة واحدة النهارده. دقيقة وتخلص.".into(),
        Some(n) => {
            format!("عندك {} النهارده. يلا نبدأ بجلسة قصيرة.", super::count::count(n, &super::count::REVIEW))
        }
    }
}
