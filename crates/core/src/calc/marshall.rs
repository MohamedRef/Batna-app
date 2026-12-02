//! Modified Marshall score: organ failure in acute pancreatitis.
//!
//! The revised Atlanta classification (Banks et al., Gut 2013, table 2)
//! defines organ failure as a score of 2 or more in any of three systems:
//! respiratory (PaO2/FiO2), renal (creatinine) and cardiovascular (systolic
//! pressure off inotropes). Organ failure that resolves within 48 h is
//! transient (moderately severe pancreatitis); beyond 48 h it is persistent
//! (severe). The book names the Marshall score among the severity scores
//! (Lecture 15, p. 285) without printing it.

use super::{Area, CalcError, CalcSpec, Guide, Inputs, Outcome, Part, choice, normals, num};

const CIRCULATION: &[(&str, &str)] = &[
    ("normal", "SBP ≥ 90 mmHg"),
    ("fluid_responsive", "SBP < 90, fluid responsive"),
    ("not_responsive", "SBP < 90, not fluid responsive"),
    ("ph_lt_7_3", "SBP < 90, pH < 7.3"),
    ("ph_lt_7_2", "SBP < 90, pH < 7.2"),
];

pub const SPEC: CalcSpec = CalcSpec {
    id: "modified_marshall",
    name: "Modified Marshall (organ failure)",
    area: Area::Pancreas,
    fields: &[
        num("pao2_fio2", "PaO2 / FiO2", "mmHg", 20.0, 700.0, 1.0)
            .hint("PaO2 (mmHg) ÷ FiO2; room air is 0.21, so PaO2 80 on air gives 381."),
        num("creatinine_mg_dl", "Creatinine", "mg/dL", 0.1, 20.0, 0.1)
            .normal_as(normals::CREATININE_MG_DL)
            .hint("µmol/L ÷ 88.4 = mg/dL."),
        choice("circulation", "Systolic blood pressure (off inotropes)", CIRCULATION),
    ],
    source: "Banks 2013 (revised Atlanta, modified Marshall); book Lecture 15, p. 285 names it",
    compute,
};

fn compute(i: &Inputs) -> Result<Outcome, CalcError> {
    let pf = i.get_pos("pao2_fio2")?;
    let cr = i.get_pos("creatinine_mg_dl")?;
    let circ = i.get_choice(
        "circulation",
        &["normal", "fluid_responsive", "not_responsive", "ph_lt_7_3", "ph_lt_7_2"],
    )?;
    let resp: f64 = if pf > 400.0 {
        0.0
    } else if pf > 300.0 {
        1.0
    } else if pf > 200.0 {
        2.0
    } else if pf > 101.0 {
        3.0
    } else {
        4.0
    };
    let renal = if cr < 1.4 {
        0.0
    } else if cr < 1.9 {
        1.0
    } else if cr <= 3.6 {
        2.0
    } else if cr <= 4.9 {
        3.0
    } else {
        4.0
    };
    let cvs = match circ {
        "normal" => 0.0,
        "fluid_responsive" => 1.0,
        "not_responsive" => 2.0,
        "ph_lt_7_3" => 3.0,
        _ => 4.0,
    };
    let failing: Vec<&str> = [("breathing", resp), ("kidneys", renal), ("circulation", cvs)]
        .into_iter()
        .filter(|(_, s)| *s >= 2.0)
        .map(|(n, _)| n)
        .collect();
    let worst = resp.max(renal).max(cvs);
    let (band, label, meaning) = if failing.is_empty() {
        (
            "modified_marshall.none",
            "No organ failure",
            "No system scores 2 or more: no organ failure by the revised Atlanta definition.".to_owned(),
        )
    } else {
        (
            "modified_marshall.failure",
            "Organ failure (2 or more)",
            format!(
                "Organ failure in {}: {} system{}. Lasting over 48 h it is persistent organ failure, severe \
                 acute pancreatitis; resolving within 48 h, moderately severe (revised Atlanta).",
                failing.join(", "),
                failing.len(),
                if failing.len() == 1 { "" } else { "s" }
            ),
        )
    };
    Ok(Outcome {
        score: Some(worst),
        display: format!("{resp} / {renal} / {cvs}"),
        band,
        label,
        meaning,
        page: Some(285),
        parts: vec![
            Part::new("Respiratory (PaO2/FiO2)", resp),
            Part::new("Renal (creatinine)", renal),
            Part::new("Cardiovascular (systolic pressure)", cvs),
        ],
        notes: vec![
            "Score each system daily: the revised Atlanta class depends on whether organ failure lasts beyond \
             48 h. The book's list (p. 285) adds GI bleeding and pulse > 90, which are not organ failure in the \
             revised classification."
                .to_owned(),
        ],
    })
}

pub const GUIDES: &[(&str, Guide)] = &[
    (
        "modified_marshall.none",
        Guide {
            next: &[
                "Goal-directed fluids (Ringer's lactate) and analgesia; score again daily for the first 48–72 h",
                "Grade the attack with the revised Atlanta classification once local complications are known",
            ],
            dd: &[
                "SIRS without organ failure: pulse > 90, fever or a high white count are SIRS, not organ failure (p. 284)",
                "Early in the attack: organ failure may still appear within 48–72 h; a rising urea or haematocrit is a warning (p. 284)",
            ],
        },
    ),
    (
        "modified_marshall.failure",
        Guide {
            next: &[
                "Admit to an intensive care or high-dependency unit (p. 283); goal-directed fluids and organ support",
                "Score again at 48 h: persistent is severe, resolved is moderately severe (revised Atlanta)",
                "Contrast CT after 72 h, or earlier if the diagnosis is in doubt, to look for necrosis",
            ],
            dd: &[
                "Breathing: ARDS, pleural effusions, fluid overload, abdominal compartment syndrome splinting the diaphragm",
                "Kidneys: under-filling (pre-renal), acute tubular necrosis, contrast nephropathy, abdominal compartment syndrome",
                "Circulation: hypovolaemia, sepsis from infected necrosis, haemorrhage into a pseudocyst, and a mimic such as myocardial infarction",
            ],
        },
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pf: f64, cr: f64, circ: &str) -> Outcome {
        compute(&Inputs::new().num("pao2_fio2", pf).num("creatinine_mg_dl", cr).choice("circulation", circ))
            .unwrap()
    }

    #[test]
    fn organ_failure_is_two_in_any_system() {
        let o = run(450.0, 1.0, "normal");
        assert_eq!((o.band, o.score), ("modified_marshall.none", Some(0.0)));
        // PaO2/FiO2 350 and creatinine 1.6: 1 and 1, still no failure.
        assert_eq!(run(350.0, 1.6, "fluid_responsive").band, "modified_marshall.none");
        // PaO2/FiO2 300 is 2: organ failure.
        let o = run(300.0, 1.0, "normal");
        assert_eq!((o.band, o.score), ("modified_marshall.failure", Some(2.0)));
        assert!(o.meaning.contains("breathing: 1 system"));
        assert_eq!(run(450.0, 1.9, "normal").band, "modified_marshall.failure");
        let o = run(100.0, 5.0, "ph_lt_7_2");
        assert_eq!(o.display, "4 / 4 / 4");
        assert!(o.meaning.contains("3 systems"));
    }
}
