//! Weekly Kt/V urea in peritoneal dialysis.
//!
//! The Nephrology book sets the target (Lecture 9, p. 316): "Weekly Kt/V
//! urea of 2" in CAPD, slightly higher for APD (and 2.2–2.4 in pregnancy,
//! Lecture 11, p. 381). Weekly peritoneal Kt/V = (dialysate urea ÷ plasma
//! urea) × 24-h drained volume × 7 ÷ V; residual renal Kt/V adds (urine urea
//! ÷ plasma urea) × 24-h urine volume × 7 ÷ V. V is total body water by
//! Watson et al., Am J Clin Nutr 1980. ISPD 2006 sets a minimum total of
//! 1.7 a week; ISPD 2020 moved to goal-directed, person-centred dialysis.
//! Haemodialysis adequacy is a per-session single-pool Kt/V (target 1.4,
//! minimum 1.2, KDOQI 2015), not computed here.

use super::{Area, CalcError, CalcSpec, Guide, Inputs, Outcome, Part, choice, num, show, shown};

const SEX: &[(&str, &str)] = &[("male", "Male"), ("female", "Female")];

pub const SPEC: CalcSpec = CalcSpec {
    id: "kt_v_pd",
    name: "Weekly Kt/V (peritoneal dialysis)",
    area: Area::Renal,
    fields: &[
        num("dialysate_urea", "24-h dialysate urea", "mg/dL", 1.0, 400.0, 0.1)
            .hint("Any unit, the same as the plasma and urine urea."),
        num("plasma_urea", "Plasma urea", "mg/dL", 1.0, 400.0, 0.1),
        num("drained_l", "Dialysate drained in 24 h", "L", 0.5, 40.0, 0.1),
        num("urine_urea", "24-h urine urea", "mg/dL", 0.0, 3000.0, 0.1).optional(),
        num("urine_l", "Urine volume in 24 h", "L", 0.0, 5.0, 0.01).optional(),
        choice("sex", "Sex", SEX),
        num("age_years", "Age", "years", 18.0, 110.0, 1.0),
        num("height_cm", "Height", "cm", 120.0, 220.0, 1.0),
        num("weight_kg", "Weight", "kg", 25.0, 250.0, 0.1),
    ],
    source: "Watson 1980 (V); ISPD 2006; book Nephrology Lecture 9, p. 316 (target 2 a week)",
    compute,
};

fn compute(i: &Inputs) -> Result<Outcome, CalcError> {
    let d = i.get_num("dialysate_urea")?;
    let p = i.get_pos("plasma_urea")?;
    let vd = i.get_pos("drained_l")?;
    let male = i.get_choice("sex", &["male", "female"])? == "male";
    let age = i.get_pos("age_years")?;
    let h = i.get_pos("height_cm")?;
    let w = i.get_pos("weight_kg")?;
    let v =
        if male { 2.447 - 0.09516 * age + 0.1074 * h + 0.3362 * w } else { -2.097 + 0.1069 * h + 0.2466 * w };
    if v <= 0.0 {
        return Err(CalcError::Invalid { field: "weight_kg", reason: "must be above zero" });
    }
    let peritoneal = d / p * vd * 7.0 / v;
    let renal = match (i.opt_num("urine_urea")?, i.opt_num("urine_l")?) {
        (Some(u), Some(ul)) => u / p * ul * 7.0 / v,
        (None, None) => 0.0,
        (Some(_), None) => {
            return Err(CalcError::Invalid { field: "urine_l", reason: "needed with the urine urea" });
        }
        (None, Some(_)) => {
            return Err(CalcError::Invalid { field: "urine_urea", reason: "needed with the urine volume" });
        }
    };
    let total = peritoneal + renal;
    let at = shown(total, 2);
    let (band, label, meaning) = if at >= 2.0 {
        (
            "kt_v_pd.target",
            "At target (2 or more)",
            "Meets the book's aim of a weekly Kt/V urea of 2 in CAPD (p. 316).",
        )
    } else if at >= 1.7 {
        (
            "kt_v_pd.minimum",
            "1.7 to below 2",
            "Above the ISPD minimum of 1.7 a week but below the book's aim of 2 (p. 316).",
        )
    } else {
        ("kt_v_pd.low", "Below 1.7", "Under-dialysis: below the ISPD minimum weekly Kt/V of 1.7.")
    };
    Ok(Outcome {
        score: Some(total),
        display: show(total, 2),
        band,
        label,
        meaning: meaning.to_owned(),
        page: Some(316),
        parts: vec![
            Part::new("Peritoneal Kt/V", peritoneal),
            Part::new("Residual renal Kt/V", renal),
            Part::new("V, total body water (L, Watson)", v),
        ],
        notes: vec![
            "APD needs slightly more than CAPD (p. 316); in pregnancy aim for 2.2–2.4 (p. 381). A good Kt/V does \
             not replace clinical adequacy: fluid balance, appetite, uraemic symptoms."
                .to_owned(),
        ],
    })
}

const LOW_NEXT: &[&str] = &[
    "Increase the dose: more or larger exchanges, a longer or extra night dwell (APD), or a higher dextrose or icodextrin long dwell (p. 316)",
    "Protect residual function: avoid nephrotoxins and NSAIDs, keep an ACE inhibitor or ARB, use diuretics for urine volume",
    "Check the peritoneal equilibration test (PET) to match the regimen to the membrane",
];

const LOW_DD: &[&str] = &[
    "Loss of residual kidney function, the most common reason for a falling Kt/V",
    "Incomplete collection or drainage: catheter malposition, constipation, a leak",
    "Membrane failure (ultrafiltration failure) or a missed exchange (adherence)",
];

pub const GUIDES: &[(&str, Guide)] = &[
    (
        "kt_v_pd.target",
        Guide {
            next: &[
                "Keep the prescription; repeat the clearance every 4–6 months or after peritonitis",
                "Judge adequacy clinically too: fluid status, blood pressure, appetite and nutrition",
            ],
            dd: &[
                "A high Kt/V with symptoms: fluid overload, malnutrition or another cause of uraemic-like symptoms",
                "A falsely high V-based result in an obese patient (Watson underestimates body water from fat-free mass)",
            ],
        },
    ),
    ("kt_v_pd.minimum", Guide { next: LOW_NEXT, dd: LOW_DD }),
    ("kt_v_pd.low", Guide { next: LOW_NEXT, dd: LOW_DD }),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worked_example() {
        // Man 50, 175 cm, 70 kg: V = 2.447 − 4.758 + 18.795 + 23.534 = 40.02 L.
        // D/P 0.9 × 10 L × 7 / 40.02 = 1.574; urine 600/60 × 0.5 × 7 / 40.02 = 0.875.
        let i = Inputs::new()
            .num("dialysate_urea", 54.0)
            .num("plasma_urea", 60.0)
            .num("drained_l", 10.0)
            .choice("sex", "male")
            .num("age_years", 50.0)
            .num("height_cm", 175.0)
            .num("weight_kg", 70.0);
        let o = compute(&i).unwrap();
        assert!((o.score.unwrap() - 1.574).abs() < 0.001);
        assert_eq!(o.band, "kt_v_pd.low");
        let o = compute(&i.num("urine_urea", 600.0).num("urine_l", 0.5)).unwrap();
        assert!((o.score.unwrap() - 2.449).abs() < 0.002);
        assert_eq!(o.band, "kt_v_pd.target");
    }

    #[test]
    fn a_half_filled_urine_pair_is_refused() {
        let i = Inputs::new()
            .num("dialysate_urea", 54.0)
            .num("plasma_urea", 60.0)
            .num("drained_l", 10.0)
            .choice("sex", "male")
            .num("age_years", 50.0)
            .num("height_cm", 175.0)
            .num("weight_kg", 70.0);
        assert!(matches!(
            compute(&i.clone().num("urine_urea", 600.0)),
            Err(CalcError::Invalid { field: "urine_l", .. })
        ));
        assert!(matches!(
            compute(&i.num("urine_l", 0.5)),
            Err(CalcError::Invalid { field: "urine_urea", .. })
        ));
    }
}
