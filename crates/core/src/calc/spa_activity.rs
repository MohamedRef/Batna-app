//! Disease activity in axial spondyloarthritis: ASDAS-CRP and BASDAI.
//!
//! Source: the Rheumatology book, Lecture 17, p. 289. BASDAI is "the gold
//! standard for measuring and following disease activity"; ASDAS is a
//! composite of back pain (BASDAI question 2), patient global, peripheral
//! pain or swelling (question 3), morning stiffness duration (question 6) and
//! CRP, with the book's figure: < 1.3 inactive, < 2.1 moderate, > 3.5 very
//! high (high in between); a change of 1.1 is clinically important
//! improvement and 2.0 major improvement.
//!
//! ASDAS-CRP (Lukas et al., Ann Rheum Dis 2009): 0.12 × back pain + 0.06 ×
//! morning stiffness duration + 0.11 × patient global + 0.07 × peripheral
//! pain/swelling + 0.58 × ln(CRP mg/L + 1), each item 0–10. CRP below 2 mg/L
//! is taken as 2 (ASAS). Bands Machado 2011, as the book's figure; ASAS 2018
//! renamed "moderate" to "low disease activity".
//!
//! BASDAI (Garrett et al., J Rheumatol 1994): six 0–10 questions; the mean
//! of questions 1–4 and of the mean of 5 and 6. 4 or more is active disease
//! (the usual threshold to start or switch a biologic, ASAS-EULAR 2022).

use super::{Area, CalcError, CalcSpec, Guide, Inputs, Outcome, Part, num, show, shown};

const fn scale(key: &'static str, label: &'static str) -> super::Field {
    num(key, label, "/ 10", 0.0, 10.0, 0.1)
}

pub const ASDAS: CalcSpec = CalcSpec {
    id: "asdas_crp",
    name: "ASDAS-CRP",
    area: Area::Rheum,
    fields: &[
        scale("back_pain", "Total back pain (BASDAI question 2)"),
        scale("stiffness_duration", "Morning stiffness duration (BASDAI question 6)"),
        scale("patient_global", "Patient global assessment"),
        scale("peripheral", "Peripheral pain or swelling (BASDAI question 3)"),
        num("crp_mg_l", "CRP", "mg/L", 0.0, 500.0, 0.1).hint("mg/dL × 10 = mg/L; below 2 counts as 2."),
        num("previous", "Previous ASDAS (for the change)", "", 0.0, 10.0, 0.1).optional(),
    ],
    source: "Lukas 2009, Machado 2011; book Rheumatology Lecture 17, p. 289",
    compute: compute_asdas,
};

fn compute_asdas(i: &Inputs) -> Result<Outcome, CalcError> {
    let crp_in = i.get_num("crp_mg_l")?;
    let crp = crp_in.max(2.0);
    let parts = vec![
        Part::new("0.12 × back pain", 0.12 * i.get_num("back_pain")?),
        Part::new("0.06 × stiffness duration", 0.06 * i.get_num("stiffness_duration")?),
        Part::new("0.11 × patient global", 0.11 * i.get_num("patient_global")?),
        Part::new("0.07 × peripheral pain/swelling", 0.07 * i.get_num("peripheral")?),
        Part::new("0.58 × ln(CRP + 1)", 0.58 * (crp + 1.0).ln()),
    ];
    let score: f64 = parts.iter().map(|p| p.points).sum();
    let at = shown(score, 1);
    let (band, label, meaning) = if at < 1.3 {
        ("asdas_crp.inactive", "Inactive disease (< 1.3)", "Inactive disease: the treat-to-target goal.")
    } else if at < 2.1 {
        (
            "asdas_crp.moderate",
            "Moderate activity (1.3 to < 2.1)",
            "Moderate disease activity in the book's figure (ASAS 2018: low disease activity), an acceptable \
             alternative target.",
        )
    } else if at <= 3.5 {
        (
            "asdas_crp.high",
            "High activity (2.1–3.5)",
            "High disease activity: treatment should be stepped up.",
        )
    } else {
        (
            "asdas_crp.very_high",
            "Very high activity (> 3.5)",
            "Very high disease activity: treatment should be stepped up.",
        )
    };
    let mut notes = Vec::new();
    if crp_in < 2.0 {
        notes.push(
            "CRP below 2 mg/L is taken as 2 (ASAS), so a normal CRP does not make the score too low."
                .to_owned(),
        );
    }
    if let Some(prev) = i.opt_num("previous")? {
        let fall = prev - shown(score, 1);
        notes.push(if fall >= 2.0 {
            format!("Fall of {}: major improvement (≥ 2.0, p. 289).", show(fall, 1))
        } else if fall >= 1.1 {
            format!("Fall of {}: clinically important improvement (≥ 1.1, p. 289).", show(fall, 1))
        } else {
            format!(
                "Change of {}: below the 1.1 for clinically important improvement (p. 289).",
                show(-fall, 1)
            )
        });
    }
    Ok(Outcome {
        score: Some(score),
        display: show(score, 1),
        band,
        label,
        meaning: meaning.to_owned(),
        page: Some(289),
        parts,
        notes,
    })
}

pub const BASDAI: CalcSpec = CalcSpec {
    id: "basdai",
    name: "BASDAI",
    area: Area::Rheum,
    fields: &[
        scale("fatigue", "1. Fatigue"),
        scale("spinal_pain", "2. Neck, back or hip pain"),
        scale("peripheral", "3. Pain or swelling in other joints"),
        scale("enthesis", "4. Tenderness to touch or pressure (entheses)"),
        scale("stiffness_severity", "5. Morning stiffness severity"),
        scale("stiffness_duration", "6. Morning stiffness duration")
            .hint("0 = none, 5 = 1 hour, 10 = 2 hours or more."),
    ],
    source: "Garrett 1994; book Rheumatology Lecture 17, p. 289",
    compute: compute_basdai,
};

fn compute_basdai(i: &Inputs) -> Result<Outcome, CalcError> {
    let q = |k| i.get_num(k);
    let (q1, q2, q3, q4, q5, q6) = (
        q("fatigue")?,
        q("spinal_pain")?,
        q("peripheral")?,
        q("enthesis")?,
        q("stiffness_severity")?,
        q("stiffness_duration")?,
    );
    let score = (q1 + q2 + q3 + q4 + (q5 + q6) / 2.0) / 5.0;
    let (band, label, meaning) = if shown(score, 1) >= 4.0 {
        (
            "basdai.active",
            "Active disease (4 or more)",
            "Active disease: with an expert's opinion, the threshold to start or switch a biologic (ASAS-EULAR 2022).",
        )
    } else {
        ("basdai.controlled", "Below 4", "Disease activity is controlled or low.")
    };
    Ok(Outcome {
        score: Some(score),
        display: show(score, 1),
        band,
        label,
        meaning: meaning.to_owned(),
        page: Some(289),
        parts: vec![
            Part::new("Questions 1–4", q1 + q2 + q3 + q4),
            Part::new("Mean of questions 5 and 6", (q5 + q6) / 2.0),
        ],
        notes: vec![
            "Self-reported: fibromyalgia gives falsely high results (p. 289). A BASDAI 50 (a 50% or 2-point fall) \
             is a response."
                .to_owned(),
        ],
    })
}

const ACTIVE_NEXT: &[&str] = &[
    "Optimise NSAIDs (two NSAIDs over 4 weeks at full dose) and physiotherapy",
    "Persistently high activity despite NSAIDs: a TNF or IL-17 inhibitor, or a JAK inhibitor (ASAS-EULAR 2022)",
    "Check for peripheral disease, enthesitis and uveitis, which the scores miss (p. 289)",
];

const ACTIVE_DD: &[&str] = &[
    "Fibromyalgia or chronic widespread pain inflating the patient-reported items (p. 289)",
    "Mechanical back pain or degenerative disease, osteoporotic fracture or spinal fracture through an ankylosed spine",
    "A raised CRP from infection or inflammatory bowel disease",
];

const QUIET_DD: &[&str] = &[
    "Inflammation the scores miss: MRI activity, enthesitis, uveitis or peripheral arthritis (p. 289)",
    "Structural damage (syndesmophytes, ankylosis) causing stiffness without activity",
];

pub const GUIDES: &[(&str, Guide)] = &[
    (
        "asdas_crp.inactive",
        Guide {
            next: &[
                "Continue treatment; consider tapering a biologic after sustained remission",
                "Exercise and physiotherapy",
            ],
            dd: QUIET_DD,
        },
    ),
    (
        "asdas_crp.moderate",
        Guide {
            next: &[
                "An acceptable target if inactive disease is not reached; reassess every 3–6 months",
                "Exercise, NSAIDs on demand",
            ],
            dd: QUIET_DD,
        },
    ),
    ("asdas_crp.high", Guide { next: ACTIVE_NEXT, dd: ACTIVE_DD }),
    ("asdas_crp.very_high", Guide { next: ACTIVE_NEXT, dd: ACTIVE_DD }),
    ("basdai.active", Guide { next: ACTIVE_NEXT, dd: ACTIVE_DD }),
    (
        "basdai.controlled",
        Guide { next: &["Continue treatment and exercise; repeat at each visit"], dd: QUIET_DD },
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asdas_worked_example() {
        // 0.12·6 + 0.06·5 + 0.11·7 + 0.07·2 + 0.58·ln(16) = 0.72 + 0.30 + 0.77 + 0.14 + 1.608 = 3.54.
        let i = Inputs::new()
            .num("back_pain", 6.0)
            .num("stiffness_duration", 5.0)
            .num("patient_global", 7.0)
            .num("peripheral", 2.0)
            .num("crp_mg_l", 15.0)
            .num("previous", 5.0);
        let o = compute_asdas(&i).unwrap();
        assert!((o.score.unwrap() - 3.538).abs() < 0.01);
        // Shown as 3.5, so banded high (2.1–3.5), as the screen reads.
        assert_eq!(o.band, "asdas_crp.high");
        assert!(o.notes[0].contains("clinically important"));
    }

    #[test]
    fn basdai_mean() {
        let i = Inputs::new()
            .num("fatigue", 6.0)
            .num("spinal_pain", 7.0)
            .num("peripheral", 3.0)
            .num("enthesis", 4.0)
            .num("stiffness_severity", 6.0)
            .num("stiffness_duration", 4.0);
        // (6 + 7 + 3 + 4 + 5) / 5 = 5.0.
        let o = compute_basdai(&i).unwrap();
        assert_eq!((o.score, o.band), (Some(5.0), "basdai.active"));
    }
}
