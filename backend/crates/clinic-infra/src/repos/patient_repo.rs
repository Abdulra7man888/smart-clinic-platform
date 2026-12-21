use crate::adapters::FieldCipher;
use crate::db::map_sqlx_error;
use clinic_domain::identity_tenancy::patient_models::{
    mask_national_id, CreateDependentRequest, PatientDashboardView, PatientProfileView,
    PatientSummaryView, UpdatePatientRequest, WalkInPatientRequest,
};
use clinic_domain::shared::{
    error::DomainError,
    etag::{format_weak_etag, matches_if_match},
    pagination::CursorPageMeta,
};
use serde_json::Value;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

const PATIENT_PROFILE_COLS: &str = r#"
    id, mrn, first_name, last_name, full_name_ar, date_of_birth,
    biological_sex::TEXT AS biological_sex, guardian_patient_id,
    guardian_relationship::TEXT AS guardian_relationship,
    registered_clinic_id, blood_type, nationality_code::TEXT AS nationality_code,
    is_vat_exempt_citizen, national_id_type::TEXT AS national_id_type,
    national_id_encrypted, address_encrypted, encryption_key_version,
    contact_email::TEXT AS contact_email, contact_phone,
    emergency_contact_name, emergency_contact_phone, emergency_contact_relation,
    chronic_conditions, surgical_history, family_history, immunizations,
    preferred_pharmacy_name, preferred_pharmacy_id, updated_at
"#;

pub async fn get_patient_profile(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    patient_id: Uuid,
) -> Result<Option<PatientProfileView>, DomainError> {
    let sql = format!("SELECT {PATIENT_PROFILE_COLS} FROM patients WHERE id = $1");
    let row = sqlx::query(&sql)
        .bind(patient_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(|r| row_to_patient_profile(r, cipher)).transpose()
}

pub async fn update_patient_profile(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    patient_id: Uuid,
    if_match: Option<&str>,
    req: &UpdatePatientRequest,
) -> Result<PatientProfileView, DomainError> {
    let current = sqlx::query(
        "SELECT updated_at, encryption_key_version FROM patients WHERE id = $1 FOR UPDATE",
    )
    .bind(patient_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Patient not found".to_string()))?;

    let current_updated: chrono::DateTime<chrono::Utc> = current.get("updated_at");
    if !matches_if_match(if_match, current_updated) {
        return Err(DomainError::ConcurrentModification {
            current_etag: Some(format_weak_etag(current_updated)),
        });
    }

    let key_ver: i16 = current.get("encryption_key_version");
    let (nid_enc, nid_hash) = match req.national_id_value.as_deref() {
        Some(v) if !v.trim().is_empty() => (
            Some(cipher.encrypt(v.trim().as_bytes(), key_ver)?),
            Some(cipher.blind_index_hmac(v)?),
        ),
        _ => (None, None),
    };
    let addr_enc = match req.address.as_deref() {
        Some(v) if !v.trim().is_empty() => Some(cipher.encrypt(v.trim().as_bytes(), key_ver)?),
        _ => None,
    };

    let sql = format!(
        r#"
        UPDATE patients
        SET first_name = COALESCE($2, first_name),
            last_name = COALESCE($3, last_name),
            full_name_ar = COALESCE($4, full_name_ar),
            date_of_birth = COALESCE($5, date_of_birth),
            biological_sex = COALESCE($6::biological_sex, biological_sex),
            blood_type = COALESCE($7, blood_type),
            national_id_type = COALESCE($8::national_id_type, national_id_type),
            national_id_encrypted = COALESCE($9, national_id_encrypted),
            national_id_hash = COALESCE($10, national_id_hash),
            contact_email = COALESCE($11::citext, contact_email),
            contact_phone = COALESCE($12, contact_phone),
            address_encrypted = COALESCE($13, address_encrypted),
            emergency_contact_name = COALESCE($14, emergency_contact_name),
            emergency_contact_phone = COALESCE($15, emergency_contact_phone),
            emergency_contact_relation = COALESCE($16, emergency_contact_relation),
            chronic_conditions = COALESCE($17, chronic_conditions),
            surgical_history = COALESCE($18, surgical_history),
            family_history = COALESCE($19, family_history),
            immunizations = COALESCE($20, immunizations)
        WHERE id = $1
        RETURNING {PATIENT_PROFILE_COLS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(patient_id)
        .bind(req.first_name.as_deref())
        .bind(req.last_name.as_deref())
        .bind(req.full_name_ar.as_deref())
        .bind(req.date_of_birth)
        .bind(req.biological_sex.as_deref())
        .bind(req.blood_type.as_deref())
        .bind(req.national_id_type.as_deref())
        .bind(nid_enc)
        .bind(nid_hash)
        .bind(req.contact_email.as_deref())
        .bind(req.contact_phone.as_deref())
        .bind(addr_enc)
        .bind(req.emergency_contact_name.as_deref())
        .bind(req.emergency_contact_phone.as_deref())
        .bind(req.emergency_contact_relation.as_deref())
        .bind(
            req.chronic_conditions
                .as_ref()
                .map(|v| Value::Array(v.clone())),
        )
        .bind(
            req.surgical_history
                .as_ref()
                .map(|v| Value::Array(v.clone())),
        )
        .bind(req.family_history.as_ref().map(|v| Value::Array(v.clone())))
        .bind(req.immunizations.as_ref().map(|v| Value::Array(v.clone())))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_patient_profile(row, cipher)
}

pub async fn find_primary_patient_id_for_user(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<Option<Uuid>, DomainError> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM patients WHERE user_id = $1 AND guardian_patient_id IS NULL AND anonymized_at IS NULL LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn list_dependents(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    guardian_patient_id: Uuid,
) -> Result<Vec<PatientProfileView>, DomainError> {
    let sql = format!(
        "SELECT {PATIENT_PROFILE_COLS} FROM patients WHERE guardian_patient_id = $1 AND anonymized_at IS NULL ORDER BY created_at ASC"
    );
    let rows = sqlx::query(&sql)
        .bind(guardian_patient_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    rows.into_iter()
        .map(|r| row_to_patient_profile(r, cipher))
        .collect()
}

pub async fn create_dependent(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    guardian_patient_id: Uuid,
    req: &CreateDependentRequest,
) -> Result<PatientProfileView, DomainError> {
    let mrn = format!(
        "MRN-{}",
        Uuid::now_v7().simple().to_string()[..12].to_ascii_uppercase()
    );
    let (nid_enc, nid_hash) = match req.national_id_value.as_deref() {
        Some(v) if !v.trim().is_empty() => (
            Some(cipher.encrypt(v.trim().as_bytes(), 1)?),
            Some(cipher.blind_index_hmac(v)?),
        ),
        _ => (None, None),
    };

    let sql = format!(
        r#"
        INSERT INTO patients (
            guardian_patient_id, guardian_relationship, mrn,
            first_name, last_name, full_name_ar, date_of_birth, biological_sex,
            nationality_code, national_id_type, national_id_encrypted, national_id_hash
        )
        VALUES (
            $1, $2::guardian_relationship, $3,
            $4, $5, $6, $7, $8::biological_sex,
            $9, $10::national_id_type, $11, $12
        )
        RETURNING {PATIENT_PROFILE_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(guardian_patient_id)
        .bind(&req.guardian_relationship)
        .bind(&mrn)
        .bind(req.first_name.trim())
        .bind(req.last_name.trim())
        .bind(req.full_name_ar.as_deref())
        .bind(req.date_of_birth)
        .bind(&req.biological_sex)
        .bind(&req.nationality_code)
        .bind(req.national_id_type.as_deref())
        .bind(nid_enc)
        .bind(nid_hash)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_patient_profile(row, cipher)
}

/// Receptionist quick walk-in registration (`SCR-048`): sets `registered_clinic_id`
/// so patient is immediately visible to clinic staff under RLS and claimable via future OTP signup.
pub async fn create_walk_in_patient(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    clinic_id: Uuid,
    req: &WalkInPatientRequest,
) -> Result<PatientProfileView, DomainError> {
    let mrn = format!(
        "MRN-{}",
        Uuid::now_v7().simple().to_string()[..12].to_ascii_uppercase()
    );
    let (nid_enc, nid_hash) = match req.national_id_value.as_deref() {
        Some(v) if !v.trim().is_empty() => (
            Some(cipher.encrypt(v.trim().as_bytes(), 1)?),
            Some(cipher.blind_index_hmac(v)?),
        ),
        _ => (None, None),
    };

    let sql = format!(
        r#"
        INSERT INTO patients (
            registered_clinic_id, guardian_relationship, mrn,
            first_name, last_name, full_name_ar, date_of_birth, biological_sex,
            nationality_code, is_vat_exempt_citizen,
            national_id_type, national_id_encrypted, national_id_hash,
            contact_phone, contact_email
        )
        VALUES (
            $1, 'Self'::guardian_relationship, $2,
            $3, $4, $5, $6, $7::biological_sex,
            $8, $9,
            $10::national_id_type, $11, $12,
            $13, $14::citext
        )
        RETURNING {PATIENT_PROFILE_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(&mrn)
        .bind(req.first_name.trim())
        .bind(req.last_name.trim())
        .bind(req.full_name_ar.as_deref())
        .bind(req.date_of_birth)
        .bind(&req.biological_sex)
        .bind(&req.nationality_code)
        .bind(req.is_vat_exempt_citizen)
        .bind(req.national_id_type.as_deref())
        .bind(nid_enc)
        .bind(nid_hash)
        .bind(req.contact_phone.trim())
        .bind(req.contact_email.as_deref())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_patient_profile(row, cipher)
}

/// Clinic-scoped search by MRN, HMAC National ID, or bilingual EN/AR name (`SCR-045`).
pub async fn search_clinic_patients(
    tx: &mut Transaction<'_, Postgres>,
    query_str: Option<&str>,
    national_id_hash: Option<&str>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<PatientSummaryView>, CursorPageMeta), DomainError> {
    let clamped = limit.clamp(1, 100);
    let q_like = query_str
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));

    let rows = sqlx::query(
        r#"
        SELECT id, mrn, first_name, last_name, full_name_ar, date_of_birth,
               biological_sex::TEXT AS biological_sex, guardian_patient_id,
               guardian_relationship::TEXT AS guardian_relationship
        FROM patients
        WHERE anonymized_at IS NULL
          AND ($1::uuid IS NULL OR id < $1)
          AND (
              ($2::text IS NULL AND $3::text IS NULL)
              OR ($3::text IS NOT NULL AND national_id_hash = $3)
              OR ($2::text IS NOT NULL AND (
                  mrn ILIKE $2
                  OR (first_name || ' ' || last_name) ILIKE $2
                  OR COALESCE(full_name_ar, '') ILIKE $2
                  OR COALESCE(contact_phone, '') ILIKE $2
              ))
          )
        ORDER BY id DESC
        LIMIT $4
        "#,
    )
    .bind(cursor)
    .bind(q_like.as_deref())
    .bind(national_id_hash)
    .bind(clamped + 1)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut items: Vec<PatientSummaryView> = rows.into_iter().map(row_to_patient_summary).collect();
    let meta = CursorPageMeta::from_items(&mut items, clamped, |p| p.id);
    Ok((items, meta))
}

/// Strictly ReBAC-scoped Doctor Patient Directory (`SCR-037`): returns ONLY patients
/// with an active or historical appointment, encounter, or async consultation with `doctor_id`.
pub async fn list_doctor_rebac_patients(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Uuid,
    query_str: Option<&str>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<PatientSummaryView>, CursorPageMeta), DomainError> {
    let clamped = limit.clamp(1, 100);
    let q_like = query_str
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));

    let rows = sqlx::query(
        r#"
        SELECT p.id, p.mrn, p.first_name, p.last_name, p.full_name_ar, p.date_of_birth,
               p.biological_sex::TEXT AS biological_sex, p.guardian_patient_id,
               p.guardian_relationship::TEXT AS guardian_relationship
        FROM patients p
        WHERE p.anonymized_at IS NULL
          AND ($3::uuid IS NULL OR p.id < $3)
          AND (
              EXISTS (SELECT 1 FROM appointments a WHERE a.clinic_id = $1 AND a.doctor_id = $2 AND a.patient_id = p.id)
              OR EXISTS (SELECT 1 FROM encounters e WHERE e.clinic_id = $1 AND e.doctor_id = $2 AND e.patient_id = p.id)
              OR EXISTS (SELECT 1 FROM async_consultations ac WHERE ac.clinic_id = $1 AND ac.doctor_id = $2 AND ac.patient_id = p.id)
          )
          AND ($4::text IS NULL OR p.mrn ILIKE $4 OR (p.first_name || ' ' || p.last_name) ILIKE $4 OR COALESCE(p.full_name_ar, '') ILIKE $4)
        ORDER BY p.id DESC
        LIMIT $5
        "#,
    )
    .bind(clinic_id)
    .bind(doctor_id)
    .bind(cursor)
    .bind(q_like.as_deref())
    .bind(clamped + 1)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut items: Vec<PatientSummaryView> = rows.into_iter().map(row_to_patient_summary).collect();
    let meta = CursorPageMeta::from_items(&mut items, clamped, |p| p.id);
    Ok((items, meta))
}

/// Lean CQRS projection for Patient Portal Dashboard (`SCR-010`).
pub async fn get_patient_dashboard(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    patient_id: Uuid,
) -> Result<PatientDashboardView, DomainError> {
    let next_appt = sqlx::query(
        r#"
        SELECT id, clinic_id, branch_id, patient_id, doctor_id, appointment_number,
               visit_type::TEXT AS visit_type, status::TEXT AS status,
               scheduled_start_at, scheduled_end_at, buffer_end_at
        FROM appointments
        WHERE patient_id = $1
          AND status IN ('PendingPayment', 'Scheduled', 'CheckedIn', 'InProgress')
          AND scheduled_end_at >= now()
        ORDER BY scheduled_start_at ASC
        LIMIT 1
        "#,
    )
    .bind(patient_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .map(|r| {
        serde_json::json!({
            "id": r.get::<Uuid, _>("id"),
            "clinic_id": r.get::<Uuid, _>("clinic_id"),
            "branch_id": r.get::<Uuid, _>("branch_id"),
            "patient_id": r.get::<Uuid, _>("patient_id"),
            "doctor_id": r.get::<Uuid, _>("doctor_id"),
            "appointment_number": r.get::<String, _>("appointment_number"),
            "visit_type": r.get::<String, _>("visit_type"),
            "status": r.get::<String, _>("status"),
            "scheduled_start_at": r.get::<chrono::DateTime<chrono::Utc>, _>("scheduled_start_at"),
            "scheduled_end_at": r.get::<chrono::DateTime<chrono::Utc>, _>("scheduled_end_at"),
            "buffer_end_at": r.get::<chrono::DateTime<chrono::Utc>, _>("buffer_end_at"),
        })
    });

    let pending_triage_count = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*) FROM appointments a
        WHERE a.patient_id = $1
          AND a.status = 'Scheduled'
          AND a.scheduled_start_at >= now()
          AND NOT EXISTS (SELECT 1 FROM triage_intakes ti WHERE ti.appointment_id = a.id)
        "#,
    )
    .bind(patient_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let unpaid_invoices_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM invoices WHERE patient_id = $1 AND status IN ('Draft', 'Issued', 'PartiallyPaid')",
    )
    .bind(patient_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let active_prescriptions_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM prescriptions WHERE patient_id = $1 AND status = 'Signed' AND expires_at >= CURRENT_DATE",
    )
    .bind(patient_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let unread_notifications_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND read_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(PatientDashboardView {
        next_appointment: next_appt,
        pending_triage_count,
        unpaid_invoices_count,
        active_prescriptions_count,
        unread_notifications_count,
    })
}

fn row_to_patient_summary(r: sqlx::postgres::PgRow) -> PatientSummaryView {
    PatientSummaryView {
        id: r.get("id"),
        mrn: r.get("mrn"),
        first_name: r.get("first_name"),
        last_name: r.get("last_name"),
        full_name_ar: r.get("full_name_ar"),
        date_of_birth: r.get("date_of_birth"),
        biological_sex: r.get("biological_sex"),
        guardian_patient_id: r.get("guardian_patient_id"),
        guardian_relationship: r.get("guardian_relationship"),
    }
}

fn row_to_patient_profile(
    r: sqlx::postgres::PgRow,
    cipher: &dyn FieldCipher,
) -> Result<PatientProfileView, DomainError> {
    let key_ver: i16 = r.get("encryption_key_version");
    let national_id_masked = match r.get::<Option<Vec<u8>>, _>("national_id_encrypted") {
        Some(ct) => {
            let pt = cipher.decrypt(&ct, key_ver)?;
            Some(mask_national_id(&String::from_utf8_lossy(&pt)))
        }
        None => None,
    };
    let address = match r.get::<Option<Vec<u8>>, _>("address_encrypted") {
        Some(ct) => {
            let pt = cipher.decrypt(&ct, key_ver)?;
            Some(String::from_utf8_lossy(&pt).to_string())
        }
        None => None,
    };

    let to_vec = |v: Value| match v {
        Value::Array(arr) => arr,
        _ => Vec::new(),
    };

    Ok(PatientProfileView {
        summary: PatientSummaryView {
            id: r.get("id"),
            mrn: r.get("mrn"),
            first_name: r.get("first_name"),
            last_name: r.get("last_name"),
            full_name_ar: r.get("full_name_ar"),
            date_of_birth: r.get("date_of_birth"),
            biological_sex: r.get("biological_sex"),
            guardian_patient_id: r.get("guardian_patient_id"),
            guardian_relationship: r.get("guardian_relationship"),
        },
        registered_clinic_id: r.get("registered_clinic_id"),
        blood_type: r.get("blood_type"),
        nationality_code: r.get("nationality_code"),
        is_vat_exempt_citizen: r.get("is_vat_exempt_citizen"),
        national_id_type: r.get("national_id_type"),
        national_id_masked,
        contact_email: r.get("contact_email"),
        contact_phone: r.get("contact_phone"),
        address,
        emergency_contact_name: r.get("emergency_contact_name"),
        emergency_contact_phone: r.get("emergency_contact_phone"),
        emergency_contact_relation: r.get("emergency_contact_relation"),
        chronic_conditions: to_vec(r.get("chronic_conditions")),
        surgical_history: to_vec(r.get("surgical_history")),
        family_history: to_vec(r.get("family_history")),
        immunizations: to_vec(r.get("immunizations")),
        preferred_pharmacy_name: r.get("preferred_pharmacy_name"),
        preferred_pharmacy_id: r.get("preferred_pharmacy_id"),
        updated_at: r.get("updated_at"),
    })
}
