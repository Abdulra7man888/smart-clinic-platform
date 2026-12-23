//! Clinical Decision Support (CDS) Strategy Engine for Drug-Allergy, Drug-Drug Interaction,
//! and Duplicate Therapy safety checks (`FR-4.5`, `SCR-033`).
//!
//! Uses pre-indexed `HashMap` / `HashSet` lookups so evaluation runs in
//! `O(A + M + C * (K + I))` time and `O(A + M + C)` space with zero nested full scans.

use crate::shared::error::{DomainError, FieldError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CdsAlertType {
    DrugAllergy,
    DrugDrugInteraction,
    DuplicateTherapy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CdsSeverity {
    Mild,
    Moderate,
    Severe,
    LifeThreatening,
}

impl CdsSeverity {
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "lifethreatening" | "life_threatening" | "critical" | "contraindicated" => {
                Self::LifeThreatening
            }
            "severe" | "high" | "major" => Self::Severe,
            "moderate" | "medium" => Self::Moderate,
            _ => Self::Mild,
        }
    }

    pub fn requires_override(self) -> bool {
        matches!(self, Self::Severe | Self::LifeThreatening)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdsAlertView {
    pub alert_type: CdsAlertType,
    pub severity: CdsSeverity,
    pub formulary_drug_id: Uuid,
    pub conflicting_allergen_or_drug: String,
    pub message: String,
    pub requires_override_justification: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CdsCheckRequest {
    pub patient_id: Uuid,
    pub formulary_drug_ids: Vec<Uuid>,
}

impl CdsCheckRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.formulary_drug_ids.is_empty() || self.formulary_drug_ids.len() > 25 {
            return Err(DomainError::ValidationFields {
                detail: "One or more CDS check fields are invalid".to_string(),
                field_errors: vec![FieldError {
                    field: "formulary_drug_ids".to_string(),
                    code: "INVALID_LENGTH".to_string(),
                    message: "formulary_drug_ids must contain between 1 and 25 drug IDs"
                        .to_string(),
                }],
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdsCheckResponse {
    pub has_high_severity_alerts: bool,
    pub alerts: Vec<CdsAlertView>,
}

#[derive(Debug, Clone)]
pub struct CdsDrugProfile {
    pub id: Uuid,
    pub generic_name: String,
    pub brand_name: Option<String>,
    pub strength: String,
    pub dosage_form: String,
    pub active_ingredients: Vec<String>,
    pub rxnorm_code: Option<String>,
    pub atc_code: Option<String>,
    pub drug_class: Option<String>,
    pub allergy_cross_reactivity_classes: Vec<String>,
    pub interaction_codes: Vec<Value>,
}

#[derive(Debug, Clone)]
pub struct CdsPatientAllergy {
    pub allergen_name: String,
    pub rxnorm_or_atc_code: Option<String>,
    pub reaction: String,
    pub severity: CdsSeverity,
}

#[derive(Debug, Clone)]
pub struct CdsActiveMedication {
    pub formulary_drug_id: Uuid,
    pub drug_name: String,
    pub generic_name: String,
    pub active_ingredients: Vec<String>,
    pub rxnorm_code: Option<String>,
    pub atc_code: Option<String>,
    pub interaction_codes: Vec<Value>,
}

#[derive(Debug, Clone)]
struct ReverseInteractionRule {
    source_drug_id: Uuid,
    source_drug_name: String,
    severity: CdsSeverity,
    custom_message: Option<String>,
}

/// Evaluates all 3 clinical decision support strategies (Allergy, Drug-Drug Interaction,
/// Duplicate Therapy) in `O(A + M + C * (K + I))` time and `O(A + M + C)` space.
pub fn evaluate_cds(
    candidates: &[CdsDrugProfile],
    active_allergies: &[CdsPatientAllergy],
    active_meds: &[CdsActiveMedication],
) -> CdsCheckResponse {
    let mut alerts = Vec::new();
    let mut seen_keys: HashSet<(CdsAlertType, Uuid, String)> = HashSet::new();

    // 1. Pre-index patient's active allergies by code and normalized allergen term
    let mut allergy_by_code: HashMap<String, Vec<&CdsPatientAllergy>> = HashMap::new();
    let mut allergy_by_term: HashMap<String, Vec<&CdsPatientAllergy>> = HashMap::new();
    for al in active_allergies {
        if let Some(code) = norm_opt(al.rxnorm_or_atc_code.as_deref()) {
            allergy_by_code.entry(code).or_default().push(al);
        }
        let name = norm(&al.allergen_name);
        if !name.is_empty() {
            allergy_by_term.entry(name).or_default().push(al);
        }
    }

    // 2. Pre-index active medications + co-prescribed candidates for interaction & duplicate checks
    let mut med_by_code: HashMap<String, Vec<(Option<Uuid>, String)>> = HashMap::new();
    let mut med_by_term: HashMap<String, Vec<(Option<Uuid>, String)>> = HashMap::new();
    let mut active_drug_ids: HashMap<Uuid, String> = HashMap::new();
    let mut active_ingredients_map: HashMap<String, String> = HashMap::new();
    let mut rev_inter_by_code: HashMap<String, Vec<ReverseInteractionRule>> = HashMap::new();
    let mut rev_inter_by_term: HashMap<String, Vec<ReverseInteractionRule>> = HashMap::new();

    for m in active_meds {
        active_drug_ids.insert(m.formulary_drug_id, m.drug_name.clone());
        for entry in &m.interaction_codes {
            let Some(obj) = entry.as_object() else {
                continue;
            };
            let sev = obj
                .get("severity")
                .and_then(Value::as_str)
                .map(CdsSeverity::from_str_lossy)
                .unwrap_or(CdsSeverity::Moderate);
            let msg = obj
                .get("message")
                .and_then(Value::as_str)
                .map(str::to_string);
            let rule = ReverseInteractionRule {
                source_drug_id: m.formulary_drug_id,
                source_drug_name: m.drug_name.clone(),
                severity: sev,
                custom_message: msg,
            };
            for field in ["atc", "atc_code", "rxnorm", "rxnorm_code", "code"] {
                if let Some(code) = obj.get(field).and_then(Value::as_str) {
                    let n = norm(code);
                    if !n.is_empty() {
                        rev_inter_by_code.entry(n).or_default().push(rule.clone());
                    }
                }
            }
            for field in ["drug", "generic_name", "ingredient", "name"] {
                if let Some(term) = obj.get(field).and_then(Value::as_str) {
                    let n = norm(term);
                    if !n.is_empty() {
                        rev_inter_by_term.entry(n).or_default().push(rule.clone());
                    }
                }
            }
        }
        if let Some(c) = norm_opt(m.atc_code.as_deref()) {
            med_by_code
                .entry(c)
                .or_default()
                .push((Some(m.formulary_drug_id), m.drug_name.clone()));
        }
        if let Some(c) = norm_opt(m.rxnorm_code.as_deref()) {
            med_by_code
                .entry(c)
                .or_default()
                .push((Some(m.formulary_drug_id), m.drug_name.clone()));
        }
        let g = norm(&m.generic_name);
        if !g.is_empty() {
            med_by_term
                .entry(g.clone())
                .or_default()
                .push((Some(m.formulary_drug_id), m.drug_name.clone()));
            active_ingredients_map
                .entry(g)
                .or_insert_with(|| m.drug_name.clone());
        }
        for ing in &m.active_ingredients {
            let n = norm(ing);
            if !n.is_empty() {
                med_by_term
                    .entry(n.clone())
                    .or_default()
                    .push((Some(m.formulary_drug_id), m.drug_name.clone()));
                active_ingredients_map
                    .entry(n)
                    .or_insert_with(|| m.drug_name.clone());
            }
        }
    }

    // Also index candidate drugs so co-prescribed drug-drug interactions are caught within one Rx
    for cand in candidates {
        let display = cand.display_name();
        for code in [cand.atc_code.as_deref(), cand.rxnorm_code.as_deref()]
            .into_iter()
            .flatten()
        {
            let n = norm(code);
            if !n.is_empty() {
                med_by_code
                    .entry(n)
                    .or_default()
                    .push((Some(cand.id), display.clone()));
            }
        }
        let g = norm(&cand.generic_name);
        if !g.is_empty() {
            med_by_term
                .entry(g)
                .or_default()
                .push((Some(cand.id), display.clone()));
        }
    }

    let mut seen_candidate_ids: HashSet<Uuid> = HashSet::new();

    for drug in candidates {
        let display = drug.display_name();

        // Strategy A: Drug-Allergy & Cross-Reactivity Check
        let mut matched_allergies: Vec<&CdsPatientAllergy> = Vec::new();
        for code in [drug.rxnorm_code.as_deref(), drug.atc_code.as_deref()]
            .into_iter()
            .flatten()
        {
            if let Some(hits) = allergy_by_code.get(&norm(code)) {
                matched_allergies.extend(hits.iter().copied());
            }
        }
        let mut drug_terms: Vec<String> = vec![norm(&drug.generic_name)];
        if let Some(cls) = &drug.drug_class {
            drug_terms.push(norm(cls));
        }
        drug_terms.extend(drug.active_ingredients.iter().map(|s| norm(s)));
        drug_terms.extend(
            drug.allergy_cross_reactivity_classes
                .iter()
                .map(|s| norm(s)),
        );
        for term in drug_terms.into_iter().filter(|t| !t.is_empty()) {
            if let Some(hits) = allergy_by_term.get(&term) {
                matched_allergies.extend(hits.iter().copied());
            }
        }
        for al in matched_allergies {
            let key = (CdsAlertType::DrugAllergy, drug.id, norm(&al.allergen_name));
            if seen_keys.insert(key) {
                alerts.push(CdsAlertView {
                    alert_type: CdsAlertType::DrugAllergy,
                    severity: al.severity,
                    formulary_drug_id: drug.id,
                    conflicting_allergen_or_drug: al.allergen_name.clone(),
                    message: format!(
                        "Allergy conflict: {display} matches documented {} allergy ({:?}: {}).",
                        al.allergen_name, al.severity, al.reaction
                    ),
                    requires_override_justification: al.severity.requires_override(),
                });
            }
        }

        // Strategy B: Drug-Drug Interaction Check against active meds & co-prescribed items
        for entry in &drug.interaction_codes {
            let Some(obj) = entry.as_object() else {
                continue;
            };
            let sev = obj
                .get("severity")
                .and_then(Value::as_str)
                .map(CdsSeverity::from_str_lossy)
                .unwrap_or(CdsSeverity::Moderate);
            let custom_msg = obj.get("message").and_then(Value::as_str);
            let mut conflicts: Vec<(Option<Uuid>, String)> = Vec::new();
            for field in ["atc", "atc_code", "rxnorm", "rxnorm_code", "code"] {
                if let Some(code) = obj.get(field).and_then(Value::as_str) {
                    if let Some(hits) = med_by_code.get(&norm(code)) {
                        conflicts.extend(hits.iter().cloned());
                    }
                }
            }
            for field in ["drug", "generic_name", "ingredient", "name"] {
                if let Some(term) = obj.get(field).and_then(Value::as_str) {
                    if let Some(hits) = med_by_term.get(&norm(term)) {
                        conflicts.extend(hits.iter().cloned());
                    }
                }
            }
            for (conflict_id, conflict_name) in conflicts {
                if conflict_id == Some(drug.id) {
                    continue;
                }
                let key = (
                    CdsAlertType::DrugDrugInteraction,
                    drug.id,
                    norm(&conflict_name),
                );
                if seen_keys.insert(key) {
                    alerts.push(CdsAlertView {
                        alert_type: CdsAlertType::DrugDrugInteraction,
                        severity: sev,
                        formulary_drug_id: drug.id,
                        conflicting_allergen_or_drug: conflict_name.clone(),
                        message: custom_msg.map(str::to_string).unwrap_or_else(|| {
                            format!(
                                "Drug-drug interaction ({sev:?}): {display} interacts with {conflict_name}."
                            )
                        }),
                        requires_override_justification: sev.requires_override(),
                    });
                }
            }
        }

        // Strategy B2: Reverse Drug-Drug Interaction Check (active_med declares interaction with candidate)
        let mut rev_hits: Vec<&ReverseInteractionRule> = Vec::new();
        for code in [drug.atc_code.as_deref(), drug.rxnorm_code.as_deref()]
            .into_iter()
            .flatten()
        {
            if let Some(hits) = rev_inter_by_code.get(&norm(code)) {
                rev_hits.extend(hits.iter());
            }
        }
        let mut cand_terms = vec![norm(&drug.generic_name)];
        cand_terms.extend(drug.active_ingredients.iter().map(|s| norm(s)));
        for term in cand_terms.into_iter().filter(|t| !t.is_empty()) {
            if let Some(hits) = rev_inter_by_term.get(&term) {
                rev_hits.extend(hits.iter());
            }
        }
        for rule in rev_hits {
            if rule.source_drug_id == drug.id {
                continue;
            }
            let key = (
                CdsAlertType::DrugDrugInteraction,
                drug.id,
                norm(&rule.source_drug_name),
            );
            if seen_keys.insert(key) {
                alerts.push(CdsAlertView {
                    alert_type: CdsAlertType::DrugDrugInteraction,
                    severity: rule.severity,
                    formulary_drug_id: drug.id,
                    conflicting_allergen_or_drug: rule.source_drug_name.clone(),
                    message: rule.custom_message.clone().unwrap_or_else(|| {
                        format!(
                            "Drug-drug interaction ({:?}): {display} interacts with active {}.",
                            rule.severity, rule.source_drug_name
                        )
                    }),
                    requires_override_justification: rule.severity.requires_override(),
                });
            }
        }

        // Strategy C: Duplicate Therapy Check
        let duplicate_hit = if !seen_candidate_ids.insert(drug.id) {
            Some(display.clone())
        } else if let Some(existing) = active_drug_ids.get(&drug.id) {
            Some(existing.clone())
        } else {
            let mut found = active_ingredients_map
                .get(&norm(&drug.generic_name))
                .cloned();
            if found.is_none() {
                for ing in &drug.active_ingredients {
                    if let Some(ex) = active_ingredients_map.get(&norm(ing)) {
                        found = Some(ex.clone());
                        break;
                    }
                }
            }
            found
        };

        if let Some(conflict_name) = duplicate_hit {
            let key = (
                CdsAlertType::DuplicateTherapy,
                drug.id,
                norm(&conflict_name),
            );
            if seen_keys.insert(key) {
                alerts.push(CdsAlertView {
                    alert_type: CdsAlertType::DuplicateTherapy,
                    severity: CdsSeverity::Moderate,
                    formulary_drug_id: drug.id,
                    conflicting_allergen_or_drug: conflict_name.clone(),
                    message: format!(
                        "Duplicate therapy detected: {display} overlaps with active {conflict_name}."
                    ),
                    requires_override_justification: false,
                });
            }
        }
    }

    let has_high_severity_alerts = alerts.iter().any(|a| a.requires_override_justification);
    CdsCheckResponse {
        has_high_severity_alerts,
        alerts,
    }
}

impl CdsDrugProfile {
    pub fn display_name(&self) -> String {
        match &self.brand_name {
            Some(b) if !b.trim().is_empty() => format!("{} ({})", self.generic_name, b.trim()),
            _ => self.generic_name.clone(),
        }
    }
}

fn norm(s: &str) -> String {
    s.trim().to_ascii_lowercase()
}

fn norm_opt(s: Option<&str>) -> Option<String> {
    s.map(norm).filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detects_allergy_cross_reactivity_drug_interaction_and_duplicate() {
        let amox_id = Uuid::now_v7();
        let warfarin_id = Uuid::now_v7();
        let atorva_id = Uuid::now_v7();

        let amox = CdsDrugProfile {
            id: amox_id,
            generic_name: "Amoxicillin".to_string(),
            brand_name: Some("Amoxil".to_string()),
            strength: "500 mg".to_string(),
            dosage_form: "Capsule".to_string(),
            active_ingredients: vec!["Amoxicillin".to_string()],
            rxnorm_code: Some("723".to_string()),
            atc_code: Some("J01CA04".to_string()),
            drug_class: Some("Penicillin".to_string()),
            allergy_cross_reactivity_classes: vec!["Beta-Lactam".to_string()],
            interaction_codes: vec![json!({ "atc": "B01AA03", "severity": "Severe" })],
        };
        let atorva = CdsDrugProfile {
            id: atorva_id,
            generic_name: "Atorvastatin".to_string(),
            brand_name: Some("Lipitor".to_string()),
            strength: "20 mg".to_string(),
            dosage_form: "Tablet".to_string(),
            active_ingredients: vec!["Atorvastatin".to_string()],
            rxnorm_code: Some("83367".to_string()),
            atc_code: Some("C10AA05".to_string()),
            drug_class: Some("Statin".to_string()),
            allergy_cross_reactivity_classes: vec![],
            interaction_codes: vec![],
        };

        let allergies = vec![CdsPatientAllergy {
            allergen_name: "Penicillin".to_string(),
            rxnorm_or_atc_code: None,
            reaction: "Anaphylaxis".to_string(),
            severity: CdsSeverity::Severe,
        }];
        let active_meds = vec![
            CdsActiveMedication {
                formulary_drug_id: warfarin_id,
                drug_name: "Warfarin 5 mg".to_string(),
                generic_name: "Warfarin".to_string(),
                active_ingredients: vec!["Warfarin".to_string()],
                rxnorm_code: Some("11289".to_string()),
                atc_code: Some("B01AA03".to_string()),
                interaction_codes: vec![json!({ "atc": "C10AA05", "severity": "Severe" })],
            },
            CdsActiveMedication {
                formulary_drug_id: atorva_id,
                drug_name: "Atorvastatin 20 mg".to_string(),
                generic_name: "Atorvastatin".to_string(),
                active_ingredients: vec!["Atorvastatin".to_string()],
                rxnorm_code: Some("83367".to_string()),
                atc_code: Some("C10AA05".to_string()),
                interaction_codes: vec![],
            },
        ];

        let res = evaluate_cds(&[amox, atorva], &allergies, &active_meds);
        assert!(res.has_high_severity_alerts);
        assert!(res.alerts.iter().any(
            |a| a.alert_type == CdsAlertType::DrugAllergy && a.requires_override_justification
        ));
        assert!(res.alerts.iter().any(|a| {
            a.alert_type == CdsAlertType::DrugDrugInteraction
                && a.formulary_drug_id == amox_id
                && a.requires_override_justification
        }));
        assert!(res.alerts.iter().any(|a| {
            a.alert_type == CdsAlertType::DrugDrugInteraction
                && a.formulary_drug_id == atorva_id
                && a.requires_override_justification
        }));
        assert!(res
            .alerts
            .iter()
            .any(|a| a.alert_type == CdsAlertType::DuplicateTherapy
                && !a.requires_override_justification));
    }
}
