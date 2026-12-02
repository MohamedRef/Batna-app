//! CHA₂DS₂-VASc score for atrial fibrillation: stroke risk first, then the
//! thrombotic risk when anticoagulation is held for endoscopy.
//!
//! The score exists to predict stroke in non-valvular AF: points from Lip et
//! al., Chest 2010; annual ischaemic stroke rates without anticoagulation
//! from Friberg et al., Eur Heart J 2012; who to anticoagulate from the ESC
//! 2020 AF guideline (from 2 in men, 3 in women; consider at 1 or 2). The ESC
//! 2024 guideline drops the sex point (CHA₂DS₂-VA), shown as a note.
//!
//! The book uses the score once, to grade thrombotic risk when
//! anticoagulants are held for endoscopy (Lecture 4, table p. 87, ASGE/ACG
//! 2022): AF with a score of 1–4 is low risk, ≥ 7 high risk, and AF with a
//! stroke or TIA within 3 months, rheumatic valve disease or mitral stenosis
//! is high risk whatever the score. That reading is the second line.

use super::{Area, CalcError, CalcSpec, Guide, Inputs, Outcome, Part, choice, flag, num};

const SEX: &[(&str, &str)] = &[("male", "Male"), ("female", "Female")];

pub const SPEC: CalcSpec = CalcSpec {
    id: "cha2ds2_vasc",
    name: "CHA₂DS₂-VASc",
    area: Area::Blood,
    fields: &[
        num("age_years", "Age", "years", 18.0, 110.0, 1.0),
        choice("sex", "Sex", SEX),
        flag("heart_failure", "Heart failure"),
        flag("hypertension", "Hypertension"),
        flag("diabetes", "Diabetes"),
        flag("stroke_tia", "Previous stroke, TIA or thromboembolism"),
        flag("vascular", "Vascular disease (MI, PAD, aortic plaque)"),
        flag("recent_stroke", "Stroke or TIA within the last 3 months"),
        flag("valvular", "Rheumatic valve disease or mitral stenosis"),
    ],
    source: "Lip 2010 (points), Friberg 2012 (annual stroke rates), ESC 2020 and 2024; book Lecture 4, p. 87 \
             (thrombotic risk for endoscopy, ASGE/ACG 2022)",
    compute,
};

/// Annual ischaemic stroke rate (%) without anticoagulation by score, 0–9
/// (Friberg et al., Eur Heart J 2012, Swedish AF cohort).
const STROKE_RATE: [f64; 10] = [0.2, 0.6, 2.2, 3.2, 4.8, 7.2, 9.7, 11.2, 10.8, 12.2];

fn compute(i: &Inputs) -> Result<Outcome, CalcError> {
    let age = i.get_num("age_years")?;
    let female = i.get_choice("sex", &["male", "female"])? == "female";
    let recent = i.get_flag("recent_stroke")?;
    let valvular = i.get_flag("valvular")?;
    let pts = |b: bool, p: f64| if b { p } else { 0.0 };
    let (age_pts, age_label) = if age >= 75.0 {
        (2.0, "Age ≥ 75")
    } else if age >= 65.0 {
        (1.0, "Age 65–74")
    } else {
        (0.0, "Age < 65")
    };
    let parts = vec![
        Part::new("Heart failure", pts(i.get_flag("heart_failure")?, 1.0)),
        Part::new("Hypertension", pts(i.get_flag("hypertension")?, 1.0)),
        Part::new(age_label, age_pts),
        Part::new("Diabetes", pts(i.get_flag("diabetes")?, 1.0)),
        // A stroke in the last 3 months is a previous stroke too.
        Part::new("Stroke, TIA or thromboembolism", pts(i.get_flag("stroke_tia")? || recent, 2.0)),
        Part::new("Vascular disease", pts(i.get_flag("vascular")?, 1.0)),
        Part::new("Female sex", pts(female, 1.0)),
    ];
    let score: f64 = parts.iter().map(|p| p.points).sum();
    // ESC 2020: the decision rests on the score without the sex point (the
    // same number as the ESC 2024 CHA₂DS₂-VA).
    let base = score - pts(female, 1.0);
    let rate = STROKE_RATE[(score as usize).min(9)];
    let (band, label, meaning) = if valvular {
        (
            "cha2ds2_vasc.valvular",
            "Valvular AF: anticoagulate",
            "AF with rheumatic mitral stenosis is high stroke risk whatever the score: the score does not \
             apply, and a vitamin K antagonist (warfarin) is the anticoagulant, not a DOAC."
                .to_owned(),
        )
    } else if base >= 2.0 {
        (
            "cha2ds2_vasc.oac",
            "Anticoagulate (≥ 2 men, ≥ 3 women)",
            format!(
                "High stroke risk: about {rate}% a year without anticoagulation (Friberg 2012). Oral \
                 anticoagulation is recommended (ESC 2020), a DOAC first."
            ),
        )
    } else if base >= 1.0 {
        (
            "cha2ds2_vasc.consider",
            "Consider anticoagulation (1 men, 2 women)",
            format!(
                "Intermediate stroke risk: about {rate}% a year without anticoagulation (Friberg 2012). Consider \
                 oral anticoagulation, weighing bleeding risk and the patient's wishes (ESC 2020)."
            ),
        )
    } else {
        (
            "cha2ds2_vasc.no_oac",
            "Low stroke risk (0 men, 1 women)",
            format!(
                "Low stroke risk: about {rate}% a year (Friberg 2012). No anticoagulation and no antiplatelet \
                 for stroke prevention (ESC 2020)."
            ),
        )
    };
    let endoscopy = if recent || valvular {
        "Anticoagulation held for endoscopy (book p. 87, ASGE/ACG 2022): high thrombotic risk whatever the \
         score, because of a stroke or TIA within 3 months, rheumatic valve disease or mitral stenosis: \
         bridge with heparin."
    } else if score >= 7.0 {
        "Anticoagulation held for endoscopy (book p. 87, ASGE/ACG 2022): a score of 7 or more is high \
         thrombotic risk: consider heparin bridging."
    } else if score >= 5.0 {
        "Anticoagulation held for endoscopy (book p. 87): 5–6 falls between the book's rows (1–4 low, 7 or more \
         high): decide case by case."
    } else {
        "Anticoagulation held for endoscopy (book p. 87, ASGE): 1–4 is low thrombotic risk: no bridging."
    };
    let mut notes = vec![endoscopy.to_owned()];
    if !valvular {
        notes.push(format!(
            "CHA₂DS₂-VA (ESC 2024, no sex point): {base}. ESC 2024 recommends anticoagulation from 2 and \
             considers it at 1, for men and women alike."
        ));
    }
    if recent {
        notes.push(
            "After an acute ischaemic stroke, the timing of starting anticoagulation depends on the stroke size \
             (ELAN 2023: early start is safe)."
                .to_owned(),
        );
    }
    Ok(Outcome {
        score: Some(score),
        display: format!("{score}"),
        band,
        label,
        meaning,
        page: Some(87),
        parts,
        notes,
    })
}

const ENDOSCOPY: &str = "If anticoagulation is held for a high-risk endoscopy: warfarin stops 5 days before \
                         (INR < 1.5 on the day), a DOAC 3 days before (5 for dabigatran with CrCl 30–50); bridge \
                         with LMWH only at high thrombotic risk; restart warfarin that evening and a DOAC 2–3 days \
                         after (book pp. 87–89)";

const DD: &[&str] = &[
    "Valvular AF (moderate to severe mitral stenosis or a mechanical valve): the score does not apply; warfarin",
    "Another source of emboli: carotid stenosis, left ventricular thrombus after MI, endocarditis, atrial myxoma, a patent foramen ovale",
    "Atrial flutter carries the same stroke risk and is scored the same way",
];

pub const GUIDES: &[(&str, Guide)] = &[
    (
        "cha2ds2_vasc.no_oac",
        Guide {
            next: &[
                "No anticoagulant and no aspirin for stroke prevention; reassess the score every year and at each new risk factor (ESC 2020)",
                "Rate or rhythm control, and look for the cause of the AF: thyroid, alcohol, valve disease, sleep apnoea",
                ENDOSCOPY,
            ],
            dd: DD,
        },
    ),
    (
        "cha2ds2_vasc.consider",
        Guide {
            next: &[
                "Consider a DOAC: weigh the stroke risk against the bleeding risk and the patient's wishes (ESC 2020)",
                "Correct modifiable bleeding risks: blood pressure, alcohol, NSAIDs, labile INR",
                ENDOSCOPY,
            ],
            dd: DD,
        },
    ),
    (
        "cha2ds2_vasc.oac",
        Guide {
            next: &[
                "Start a DOAC (apixaban, rivaroxaban, edoxaban or dabigatran), dosed by age, weight and renal function; warfarin if a DOAC cannot be used (ESC 2020)",
                "A high bleeding risk is a reason to fix modifiable factors and follow closely, not to withhold anticoagulation",
                ENDOSCOPY,
            ],
            dd: DD,
        },
    ),
    (
        "cha2ds2_vasc.valvular",
        Guide {
            next: &[
                "Warfarin (target INR 2–3, or as the valve needs); DOACs are not used with moderate to severe mitral stenosis or a mechanical valve",
                "Held for endoscopy: high thrombotic risk, so bridge with LMWH (book pp. 87–89)",
                "Echocardiography to grade the valve disease and plan its treatment",
            ],
            dd: &[
                "Mild mitral regurgitation or a bioprosthetic valve is not valvular AF: score it as usual",
                "Another source of emboli: left atrial thrombus (TOE), endocarditis, atrial myxoma",
            ],
        },
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn base(age: f64, sex: &str) -> Inputs {
        Inputs::new().num("age_years", age).choice("sex", sex)
    }

    #[test]
    fn points_and_stroke_bands() {
        let o = compute(&base(60.0, "male")).unwrap();
        assert_eq!((o.score, o.band), (Some(0.0), "cha2ds2_vasc.no_oac"));
        assert!(o.meaning.contains("0.2%"));
        // Under 65 the age line says so (it read "Age 65–74" with 0 points).
        assert_eq!(o.parts[2].label, "Age < 65");
        assert!(o.notes[0].contains("no bridging"));
        // A 70-year-old woman with hypertension: 1 + 1 + 1 = 3; without the
        // sex point 2, so anticoagulate.
        let o = compute(&base(70.0, "female").flag("hypertension", true)).unwrap();
        assert_eq!((o.score, o.band), (Some(3.0), "cha2ds2_vasc.oac"));
        assert!(o.meaning.contains("3.2%"));
        assert!(o.notes[1].contains("CHA₂DS₂-VA (ESC 2024, no sex point): 2"));
        // A woman of 66 alone: 2, consider.
        assert_eq!(compute(&base(66.0, "female")).unwrap().band, "cha2ds2_vasc.consider");
        // A woman under 65 with nothing else: 1, low.
        assert_eq!(compute(&base(50.0, "female")).unwrap().band, "cha2ds2_vasc.no_oac");
        // 80, woman, HF, HTN, DM, stroke, vascular: 2 + 1 + 1 + 1 + 1 + 2 + 1 = 9.
        let o = compute(
            &base(80.0, "female")
                .flag("heart_failure", true)
                .flag("hypertension", true)
                .flag("diabetes", true)
                .flag("stroke_tia", true)
                .flag("vascular", true),
        )
        .unwrap();
        assert_eq!((o.score, o.band), (Some(9.0), "cha2ds2_vasc.oac"));
        assert!(o.notes[0].contains("7 or more"));
        let o = compute(&base(76.0, "male").flag("stroke_tia", true).flag("diabetes", true)).unwrap();
        assert_eq!(o.score, Some(5.0));
        assert!(o.notes[0].contains("case by case"));
    }

    #[test]
    fn the_books_forced_high_items() {
        // A recent TIA in a man of 60: scored as a stroke (2), and high
        // thrombotic risk for endoscopy whatever the score (p. 87).
        let o = compute(&base(60.0, "male").flag("recent_stroke", true)).unwrap();
        assert_eq!((o.score, o.band), (Some(2.0), "cha2ds2_vasc.oac"));
        assert!(o.notes[0].contains("whatever the score"));
        let o = compute(&base(40.0, "female").flag("valvular", true)).unwrap();
        assert_eq!(o.band, "cha2ds2_vasc.valvular");
        assert!(o.notes[0].contains("whatever the score"));
    }
}
