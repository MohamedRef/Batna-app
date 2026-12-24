//! Sister items that share a book quote but not its `update:` (critic
//! rounds 2026-12-01 and 2026-12-24).
//!
//! When a guideline changed a fact, every item that tests that fact needs
//! the `update:` note, or the learner meets the old number with no warning
//! in one item and with one in its sister. Items in one lecture and topic
//! with the same `src.quote` usually test the same fact, so when only some
//! of them carry an `update:`, the rest are listed for a human to read.
//! Many such groups are different facts from one table and rightly differ,
//! so this only warns: `validate` prints the count and
//! `batna-tools sisters [--list <lecture or course>]` names each group.

use std::collections::BTreeMap;
use std::path::Path;

use batna_core::content::{Index, Lecture};

/// One group: the items with an update and the sisters without one.
#[derive(Debug, PartialEq)]
pub struct Group {
    pub topic: String,
    pub with: Vec<String>,
    pub without: Vec<String>,
}

/// Per (topic, quote): the first item's position, the ids with an update and those without.
type Tally = BTreeMap<(String, String), (usize, Vec<String>, Vec<String>)>;

/// The groups of one lecture, in the order their first item appears.
pub fn groups(lec: &Lecture) -> Vec<Group> {
    let mut by_quote = Tally::new();
    for (pos, item) in lec.items.iter().enumerate() {
        let Some(quote) = item.src.quote.as_deref().map(str::trim).filter(|q| !q.is_empty()) else {
            continue;
        };
        let topic = item.topic.clone().unwrap_or_default();
        let entry = by_quote.entry((topic, quote.to_owned())).or_insert((pos, Vec::new(), Vec::new()));
        if item.update.is_some() {
            entry.1.push(item.id.clone());
        } else {
            entry.2.push(item.id.clone());
        }
    }
    let mut out: Vec<(usize, Group)> = by_quote
        .into_iter()
        .filter(|(_, (_, with, without))| !with.is_empty() && !without.is_empty())
        .map(|((topic, _), (pos, with, without))| (pos, Group { topic, with, without }))
        .collect();
    out.sort_by_key(|(pos, _)| *pos);
    out.into_iter().map(|(_, g)| g).collect()
}

/// The summary tail for `validate`, empty when nothing is listed.
pub fn line(count: usize) -> String {
    if count == 0 {
        String::new()
    } else {
        format!("\nsister items without the update: {count} group(s), see `batna-tools sisters`")
    }
}

/// `batna-tools sisters [--list <lecture or course>]`.
pub fn run(root: &Path, args: &[String]) -> Result<String, Vec<String>> {
    let only = crate::flag(args, "--list");
    let content = root.join("content");
    let text = std::fs::read_to_string(content.join("index.yaml")).map_err(|e| vec![e.to_string()])?;
    let index: Index = serde_yaml_ng::from_str(&text).map_err(|e| vec![e.to_string()])?;
    let mut out = Vec::new();
    let mut count = 0;
    for entry in &index.lectures {
        if let Some(only) = only
            && entry.id != only
            && entry.id.split_once('.').map(|(c, _)| c) != Some(only)
        {
            continue;
        }
        let (chapter, num) = entry.id.split_once('.').unwrap_or((&entry.id, ""));
        let path = content.join(chapter).join(format!("{num}.yaml"));
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue; // not written yet
        };
        let lec: Lecture =
            serde_yaml_ng::from_str(&text).map_err(|e| vec![format!("{}: {e}", path.display())])?;
        for g in groups(&lec) {
            count += 1;
            out.push(format!(
                "{}\t{}\twith update: {}\twithout: {}",
                entry.id,
                g.topic,
                g.with.join(", "),
                g.without.join(", ")
            ));
        }
    }
    out.push(format!(
        "{count} group(s) share a quote and topic with only some items carrying `update:`; add it where they test the same fact"
    ));
    Ok(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lecture(items: &str) -> Lecture {
        let text = format!(
            "schema: batna.content/v1\nlecture: hb.L01\ntitle: T\nbook: {{ chapter: 1, pages: [1, 2] }}\ntopics:\n  - {{ id: a, title: A }}\n  - {{ id: b, title: B }}\nitems:\n{items}"
        );
        serde_yaml_ng::from_str(&text).unwrap()
    }

    fn card(id: &str, topic: &str, quote: &str, update: bool) -> String {
        let update =
            if update { "    update: { text: New target 7-8., ref: \"Consensus, 2021\" }\n" } else { "" };
        format!(
            "  - id: {id}\n    kind: card\n    topic: {topic}\n    front: Q?\n    back: A.\n    src: {{ page: 1, quote: \"{quote}\" }}\n    status: unverified\n{update}"
        )
    }

    #[test]
    fn a_sister_without_the_update_is_listed() {
        let lec = lecture(&format!(
            "{}{}{}",
            card("hb.L01.001", "a", "Hb between 7 and 9", true),
            card("hb.L01.002", "a", "Hb between 7 and 9", false),
            card("hb.L01.003", "a", "Another fact", false),
        ));
        assert_eq!(
            groups(&lec),
            vec![Group {
                topic: "a".into(),
                with: vec!["hb.L01.001".into()],
                without: vec!["hb.L01.002".into()]
            }]
        );
    }

    #[test]
    fn all_with_or_all_without_or_another_topic_is_fine() {
        let lec = lecture(&format!(
            "{}{}{}{}",
            card("hb.L01.001", "a", "Q1", true),
            card("hb.L01.002", "a", "Q1", true),
            card("hb.L01.003", "a", "Q2", false),
            card("hb.L01.004", "b", "Q1", false),
        ));
        assert!(groups(&lec).is_empty());
        assert_eq!(line(0), "");
        assert!(line(3).contains("3 group(s)"));
    }
}
