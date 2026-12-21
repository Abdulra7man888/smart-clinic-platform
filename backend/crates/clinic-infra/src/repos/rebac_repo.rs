use crate::db::map_sqlx_error;
use clinic_domain::shared::{auth::ActorRole, error::DomainError};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

/// Evaluates whether a `Patient` (primary account holder) can act on `target_patient_id`
/// (strictly self OR depth-1 guardian relation, mirroring `app_can_access_patient_as_self_or_guardian`).
pub async fn patient_can_access_target(
    tx: &mut Transaction<'_, Postgres>,
    current_patient_id: Uuid,
    target_patient_id: Uuid,
) -> Result<bool, DomainError> {
    if current_patient_id == target_patient_id {
        return Ok(true);
    }
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM patients WHERE id = $1 AND guardian_patient_id = $2)",
    )
    .bind(target_patient_id)
    .bind(current_patient_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

/// Evaluates Axum-layer ReBAC care relationship (Section 4 step [8]):
/// - `Doctor`: must have an active/historical appointment, encounter, or async consultation
///   with `target_patient_id` in `clinic_id` (PG RLS isolates clinics; Axum ReBAC isolates doctors!).
/// - `Nurse` / `Receptionist` / `BillingSpecialist` / `Admin`: clinic-level care relationship
///   (`app_clinic_has_patient_relationship`).
pub async fn staff_has_patient_care_relationship(
    tx: &mut Transaction<'_, Postgres>,
    role: ActorRole,
    clinic_id: Uuid,
    doctor_id: Option<Uuid>,
    target_patient_id: Uuid,
) -> Result<bool, DomainError> {
    match role {
        ActorRole::Doctor => {
            let Some(doc_id) = doctor_id else {
                return Ok(false);
            };
            sqlx::query_scalar::<_, bool>(
                r#"
                SELECT (
                    EXISTS (
                        SELECT 1 FROM appointments
                        WHERE clinic_id = $1 AND doctor_id = $2 AND patient_id = $3
                    )
                    OR EXISTS (
                        SELECT 1 FROM encounters
                        WHERE clinic_id = $1 AND doctor_id = $2 AND patient_id = $3
                    )
                    OR EXISTS (
                        SELECT 1 FROM async_consultations
                        WHERE clinic_id = $1 AND doctor_id = $2 AND patient_id = $3
                    )
                )
                "#,
            )
            .bind(clinic_id)
            .bind(doc_id)
            .bind(target_patient_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)
        }
        ActorRole::Nurse
        | ActorRole::Receptionist
        | ActorRole::BillingSpecialist
        | ActorRole::Admin => {
            sqlx::query_scalar::<_, bool>("SELECT app_clinic_has_patient_relationship($1)")
                .bind(target_patient_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(map_sqlx_error)
        }
        _ => Ok(false),
    }
}
