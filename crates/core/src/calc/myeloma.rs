//! Revised International Staging System (R-ISS) for multiple myeloma, and
//! the Dynamic IPSS (DIPSS) for primary myelofibrosis.
//!
//! R-ISS: the Hematology book's table (Lecture 11, p. 183, from Palumbo et
//! al., J Clin Oncol 2015). Stage I: ISS I (serum albumin ≥ 3.5 g/dL and
//! β2-microglobulin < 3.5 mg/L), normal LDH and no high-risk cytogenetics
//! (del(17p), t(4;14), t(14;16)). Stage III: ISS III (β2-microglobulin
//! ≥ 5.5 mg/L) with a high LDH or high-risk cytogenetics. Stage II: neither.
//! The book's slide prints "=" for ≥ and < and "mg/dL" for β2-microglobulin;
//! the paper's signs and mg/L are used. 5-year overall survival 82%, 62%
//! and 40% (Palumbo 2015).
//!
//! DIPSS (Passamonti et al., Blood 2010), which the book names with the IPSS
//! and DIPSS-plus as "the most widely used algorithms" (Lecture 9, p. 151):
//! age > 65, constitutional symptoms, WBC > 25 × 10⁹/L and blasts ≥ 1% score
//! 1 each, haemoglobin < 10 g/dL scores 2, at any time in the disease. Low 0
//! (median survival not reached), intermediate-1 1–2 (14.2 years),
//! intermediate-2 3–4 (4 years), high 5–6 (1.5 years). DIPSS-plus (Gangat
//! et al., J Clin Oncol 2011) adds unfavourable karyotype, platelets
//! < 100 × 10⁹/L and transfusion need, shown as a note.

use super::{Area, CalcError, CalcSpec, Guide, Inputs, Outcome, Part, flag, normals, num};

pub const R_ISS: CalcSpec = CalcSpec {
    id: "r_iss",
    name: "R-ISS (multiple myeloma)",
    area: Area::Blood,
    fields: &[
        num("beta2m_mg_l", "β2-microglobulin", "mg/L", 0.1, 100.0, 0.1),
        num("albumin_g_dl", "Serum albumin", "g/dL", 0.5, 7.0, 0.1).normal_as(normals::ALBUMIN_G_DL),
        flag("ldh_high", "LDH above the upper limit of normal"),
        flag("high_risk_cytogenetics", "High-risk FISH: del(17p), t(4;14) or t(14;16)"),
    ],
    source: "Palumbo 2015 (R-ISS), Greipp 2005 (ISS); book Hematology Lecture 11, p. 183",
    compute: compute_r_iss,
};

fn compute_r_iss(i: &Inputs) -> Result<Outcome, CalcError> {
    let b2m = i.get_pos("beta2m_mg_l")?;
    let alb = i.get_pos("albumin_g_dl")?;
    let ldh = i.get_flag("ldh_high")?;
    let ca = i.get_flag("high_risk_cytogenetics")?;
    let iss = if b2m >= 5.5 {
        3
    } else if b2m < 3.5 && alb >= 3.5 {
        1
    } else {
        2
    };
    let (band, label, meaning) = if iss == 1 && !ldh && !ca {
        (
            "r_iss.1",
            "R-ISS stage I",
            "Standard risk: 5-year overall survival about 82%, progression-free 55% (Palumbo 2015).",
        )
    } else if iss == 3 && (ldh || ca) {
        (
            "r_iss.3",
            "R-ISS stage III",
            "High risk: 5-year overall survival about 40%, progression-free 24% (Palumbo 2015).",
        )
    } else {
        (
            "r_iss.2",
            "R-ISS stage II",
            "Intermediate risk: 5-year overall survival about 62%, progression-free 36% (Palumbo 2015).",
        )
    };
    Ok(Outcome {
        score: None,
        display: label.trim_start_matches("R-ISS ").to_owned(),
        band,
        label,
        meaning: meaning.to_owned(),
        page: Some(183),
        parts: vec![
            Part::new("ISS stage (β2-microglobulin and albumin)", iss as f64),
            Part::met("High LDH", ldh),
            Part::met("High-risk cytogenetics", ca),
        ],
        notes: vec![
            "The book's slide prints \"=\" for the cut-offs and β2-microglobulin in mg/dL; R-ISS uses albumin \
             ≥ 3.5 g/dL with β2-microglobulin < 3.5 mg/L for ISS I, and ≥ 5.5 mg/L for ISS III. The R2-ISS \
             (2022) adds 1q gain."
                .to_owned(),
        ],
    })
}

pub const DIPSS: CalcSpec = CalcSpec {
    id: "dipss",
    name: "DIPSS (myelofibrosis, any time)",
    area: Area::Blood,
    fields: &[
        num("age_years", "Age", "years", 18.0, 110.0, 1.0),
        num("wbc_10e9_l", "WBC", "× 10⁹/L", 0.1, 500.0, 0.1).normal_as(normals::WBC_10E9_L),
        num("hb_g_dl", "Haemoglobin", "g/dL", 2.0, 25.0, 0.1).normal_as(normals::HB_G_DL),
        num("blasts_pct", "Peripheral blasts", "%", 0.0, 100.0, 0.1).normal_as(normals::BLASTS_PCT),
        flag("constitutional", "Constitutional symptoms"),
        flag("unfavourable_karyotype", "Unfavourable karyotype (DIPSS-plus)"),
        flag("platelets_lt_100", "Platelets < 100 × 10⁹/L (DIPSS-plus)"),
        flag("transfusion", "Red cell transfusion need (DIPSS-plus)"),
    ],
    source: "Passamonti 2010 (DIPSS), Gangat 2011 (DIPSS-plus); book Hematology Lecture 9, p. 151 names them",
    compute: compute_dipss,
};

fn compute_dipss(i: &Inputs) -> Result<Outcome, CalcError> {
    let parts = vec![
        Part::new("Age > 65", if i.get_num("age_years")? > 65.0 { 1.0 } else { 0.0 }),
        Part::new("WBC > 25 × 10⁹/L", if i.get_num("wbc_10e9_l")? > 25.0 { 1.0 } else { 0.0 }),
        Part::new("Hb < 10 g/dL", if i.get_num("hb_g_dl")? < 10.0 { 2.0 } else { 0.0 }),
        Part::new("Blasts ≥ 1%", if i.get_num("blasts_pct")? >= 1.0 { 1.0 } else { 0.0 }),
        Part::new("Constitutional symptoms", if i.get_flag("constitutional")? { 1.0 } else { 0.0 }),
    ];
    let total: f64 = parts.iter().map(|p| p.points).sum();
    let (band, label, meaning, category) = match total as u8 {
        0 => ("dipss.low", "Low (0)", "Low risk: median survival not reached (Passamonti 2010).", 0.0),
        1..=2 => (
            "dipss.int1",
            "Intermediate-1 (1–2)",
            "Intermediate-1 risk: median survival about 14 years.",
            1.0,
        ),
        3..=4 => {
            ("dipss.int2", "Intermediate-2 (3–4)", "Intermediate-2 risk: median survival about 4 years.", 2.0)
        }
        _ => ("dipss.high", "High (5–6)", "High risk: median survival about 1.5 years.", 3.0),
    };
    let plus_items =
        [i.get_flag("unfavourable_karyotype")?, i.get_flag("platelets_lt_100")?, i.get_flag("transfusion")?];
    let plus = category + plus_items.iter().filter(|b| **b).count() as f64;
    let plus_group = match plus as u8 {
        0 => "low (median survival about 15 years)",
        1 => "intermediate-1 (about 6.5 years)",
        2..=3 => "intermediate-2 (about 2.9 years)",
        _ => "high (about 1.3 years)",
    };
    Ok(Outcome {
        score: Some(total),
        display: format!("{total}"),
        band,
        label,
        meaning: meaning.to_owned(),
        page: Some(151),
        parts,
        notes: vec![format!(
            "DIPSS-plus (Gangat 2011): {plus} points, {plus_group}. DIPSS can be used at any time in the \
             disease; the IPSS only at diagnosis."
        )],
    })
}

const MF_DD: &[&str] = &[
    "Secondary myelofibrosis after polycythaemia vera or essential thrombocythaemia (scored by MYSEC-PM, not in Batna)",
    "Reactive marrow fibrosis: infection (TB), autoimmune disease, metastatic cancer, hairy cell leukaemia (p. 145)",
    "Myelodysplastic syndrome with fibrosis, or CML (BCR-ABL1)",
];

const MM_DD: &[&str] = &[
    "Smouldering myeloma or MGUS: no CRAB features or myeloma-defining events, so no staging for treatment",
    "AL amyloidosis with a plasma cell clone (p. 182)",
    "A raised β2-microglobulin from renal failure alone overstates the stage",
];

pub const GUIDES: &[(&str, Guide)] = &[
    (
        "r_iss.1",
        Guide {
            next: &[
                "Treat if symptomatic (CRAB or a myeloma-defining event); transplant-eligible patients get induction then autologous stem cell transplant",
                "Supportive care: bisphosphonate, treat anaemia and renal impairment, vaccines (p. 184)",
            ],
            dd: MM_DD,
        },
    ),
    (
        "r_iss.2",
        Guide {
            next: &[
                "Induction (a proteasome inhibitor, lenalidomide and dexamethasone, with daratumumab), then autologous transplant if eligible",
                "Supportive care: bisphosphonate, transfusion, renal care (p. 184)",
            ],
            dd: MM_DD,
        },
    ),
    (
        "r_iss.3",
        Guide {
            next: &[
                "Quadruplet induction and autologous transplant if eligible; high-risk cytogenetics favour tandem transplant or prolonged maintenance",
                "Clinical trial where possible; supportive care as for all stages (p. 184)",
            ],
            dd: MM_DD,
        },
    ),
    (
        "dipss.low",
        Guide {
            next: &[
                "Observe if there are no symptoms; treat anaemia or the spleen only if they trouble the patient",
                "Score again over time: DIPSS is meant to be repeated",
            ],
            dd: MF_DD,
        },
    ),
    (
        "dipss.int1",
        Guide {
            next: &[
                "Treat symptoms: a JAK inhibitor (ruxolitinib) for splenomegaly or constitutional symptoms; anaemia with ESA, danazol or transfusion",
                "Discuss allogeneic transplant if high-risk mutations (ASXL1, SRSF2) are present (p. 151)",
            ],
            dd: MF_DD,
        },
    ),
    (
        "dipss.int2",
        Guide {
            next: &[
                "Allogeneic stem cell transplant for fit patients: the only cure",
                "JAK inhibitor for the spleen and symptoms while waiting or if not a candidate",
            ],
            dd: MF_DD,
        },
    ),
    (
        "dipss.high",
        Guide {
            next: &[
                "Allogeneic stem cell transplant for fit patients",
                "Otherwise JAK inhibitor, transfusion support and palliative care; watch for blast phase",
            ],
            dd: MF_DD,
        },
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn riss(b2m: f64, alb: f64, ldh: bool, ca: bool) -> &'static str {
        compute_r_iss(
            &Inputs::new()
                .num("beta2m_mg_l", b2m)
                .num("albumin_g_dl", alb)
                .flag("ldh_high", ldh)
                .flag("high_risk_cytogenetics", ca),
        )
        .unwrap()
        .band
    }

    #[test]
    fn r_iss_stages() {
        assert_eq!(riss(2.0, 4.0, false, false), "r_iss.1");
        assert_eq!(riss(2.0, 4.0, true, false), "r_iss.2");
        assert_eq!(riss(6.0, 3.0, false, false), "r_iss.2");
        assert_eq!(riss(6.0, 3.0, false, true), "r_iss.3");
        assert_eq!(riss(4.0, 4.0, true, true), "r_iss.2");
    }

    #[test]
    fn dipss_points() {
        let i = Inputs::new()
            .num("age_years", 70.0)
            .num("wbc_10e9_l", 30.0)
            .num("hb_g_dl", 9.0)
            .num("blasts_pct", 2.0)
            .flag("constitutional", true);
        let o = compute_dipss(&i).unwrap();
        assert_eq!((o.score, o.band), (Some(6.0), "dipss.high"));
        let o = compute_dipss(
            &i.clone()
                .num("age_years", 50.0)
                .num("wbc_10e9_l", 10.0)
                .num("blasts_pct", 0.0)
                .flag("constitutional", false)
                .flag("transfusion", true),
        )
        .unwrap();
        assert_eq!((o.score, o.band), (Some(2.0), "dipss.int1"));
        assert!(o.notes[0].contains("2 points, intermediate-2"));
    }
}
