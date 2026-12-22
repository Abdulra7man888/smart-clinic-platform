//! WebSocket JWT Authentication, Mid-Call Refresh & Per-Channel RBAC/ReBAC Authorization.

use crate::state::AppState;
use chrono::{DateTime, TimeZone, Utc};
use clinic_domain::consultations_media::realtime::{WsChannel, WsErrorCode};
use clinic_domain::shared::auth::{ActorRole, RequestContext};
use clinic_infra::repos::{admission_repo, appointment_repo, rebac_repo, session_repo};
use uuid::Uuid;

#[derive(Debug)]
pub struct WsAuthError {
    pub code: WsErrorCode,
    pub message: String,
}

impl WsAuthError {
    fn new(code: WsErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// Authenticated WebSocket session state updated in place by `auth.refresh`.
#[derive(Debug, Clone)]
pub struct WsAuthState {
    pub ctx: RequestContext,
    pub role: ActorRole,
    pub token_expires_at: DateTime<Utc>,
}

/// Verifies a User Access JWT or single-session Guest JWT, checks Redis/PG revocation,
/// and validates optional `clinic_id` / `patient_profile_id` context overrides.
pub async fn authenticate_ws_token(
    state: &AppState,
    access_token: &str,
    requested_clinic_id: Option<Uuid>,
    requested_patient_profile_id: Option<Uuid>,
) -> Result<WsAuthState, WsAuthError> {
    match state.tokens.verify_guest_session_token(access_token) {
        Ok(guest) => {
            if state.cache.is_jti_revoked(guest.jti).await == Some(true) {
                return Err(WsAuthError::new(
                    WsErrorCode::Unauthorized,
                    "Guest session has been revoked",
                ));
            }
            let token_expires_at = Utc
                .timestamp_opt(guest.exp, 0)
                .single()
                .unwrap_or_else(Utc::now);
            let ctx = RequestContext {
                request_id: Uuid::now_v7(),
                token_jti: Some(guest.jti),
                token_exp: Some(guest.exp),
                clinic_id: Some(guest.clinic_id),
                clinic_ids: vec![guest.clinic_id],
                user_id: None,
                role: Some(ActorRole::Guest),
                video_session_id: Some(guest.video_session_id),
                participant_id: Some(guest.participant_id),
                ..Default::default()
            };
            return Ok(WsAuthState {
                ctx,
                role: ActorRole::Guest,
                token_expires_at,
            });
        }
        Err(clinic_domain::shared::error::DomainError::UnauthorizedWithReason {
            reason: "TOKEN_EXPIRED",
            ..
        }) => {
            return Err(WsAuthError::new(
                WsErrorCode::TokenExpired,
                "Guest session token has expired",
            ));
        }
        Err(_) => {}
    }

    let claims = state
        .tokens
        .verify_access_token(access_token)
        .map_err(|e| {
            let msg = e.to_string();
            if msg.to_ascii_lowercase().contains("expired") {
                WsAuthError::new(WsErrorCode::TokenExpired, "Access token has expired")
            } else {
                WsAuthError::new(WsErrorCode::Unauthorized, "Invalid access token")
            }
        })?;

    let jti_revoked = state.cache.is_jti_revoked(claims.jti).await;
    let sid_revoked = state.cache.is_session_revoked(claims.sid).await;
    if jti_revoked == Some(true) || sid_revoked == Some(true) {
        return Err(WsAuthError::new(
            WsErrorCode::Unauthorized,
            "Session has been revoked",
        ));
    }

    if jti_revoked.is_none() || sid_revoked.is_none() {
        let probe_ctx = RequestContext {
            request_id: Uuid::now_v7(),
            user_id: Some(claims.sub),
            role: Some(claims.role),
            ..Default::default()
        };
        match state.db.begin_tx(&probe_ctx).await {
            Ok(mut tx) => {
                let active = session_repo::is_session_active(&mut tx, claims.sid)
                    .await
                    .unwrap_or(false);
                let _ = tx.rollback().await;
                if !active {
                    return Err(WsAuthError::new(
                        WsErrorCode::Unauthorized,
                        "Session has been revoked or expired",
                    ));
                }
            }
            Err(_) if state.config.app_env != "test" => {
                return Err(WsAuthError::new(
                    WsErrorCode::Unauthorized,
                    "Unable to verify session revocation state",
                ));
            }
            Err(_) => {}
        }
    }

    let effective_clinic = if let Some(cid) = requested_clinic_id {
        if claims.role.is_clinic_staff_or_doctor()
            && !claims.is_platform_admin
            && !claims.clinic_ids.contains(&cid)
        {
            return Err(WsAuthError::new(
                WsErrorCode::RebacForbidden,
                "Not authorized for the requested clinic workspace",
            ));
        }
        Some(cid)
    } else if claims.clinic_ids.len() == 1 {
        Some(claims.clinic_ids[0])
    } else {
        None
    };

    let mut ctx = RequestContext {
        request_id: Uuid::now_v7(),
        session_id: Some(claims.sid),
        token_jti: Some(claims.jti),
        token_exp: Some(claims.exp),
        clinic_id: effective_clinic,
        clinic_ids: claims.clinic_ids.clone(),
        user_id: Some(claims.sub),
        role: Some(claims.role),
        patient_id: claims.patient_id,
        doctor_id: claims.doctor_id,
        is_platform_admin: claims.is_platform_admin,
        mfa_verified: claims.mfa,
        ..Default::default()
    };

    if claims.role == ActorRole::Patient {
        if let Some(target_pid) = requested_patient_profile_id {
            let primary_pid = claims.patient_id.ok_or_else(|| {
                WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "No primary patient profile associated with this account",
                )
            })?;
            if target_pid != primary_pid {
                let mut tx = state.db.begin_tx(&ctx).await.map_err(|_| {
                    WsAuthError::new(
                        WsErrorCode::Unauthorized,
                        "Failed to verify dependent scope",
                    )
                })?;
                let allowed =
                    rebac_repo::patient_can_access_target(&mut tx, primary_pid, target_pid)
                        .await
                        .unwrap_or(false);
                let _ = tx.rollback().await;
                if !allowed {
                    return Err(WsAuthError::new(
                        WsErrorCode::RebacForbidden,
                        "Requested patient profile is not a managed dependent",
                    ));
                }
                ctx.patient_id = Some(target_pid);
            }
        }
    }

    let token_expires_at = Utc
        .timestamp_opt(claims.exp, 0)
        .single()
        .unwrap_or_else(Utc::now);

    Ok(WsAuthState {
        ctx,
        role: claims.role,
        token_expires_at,
    })
}

/// Enforces strict per-channel RBAC/ReBAC authorization for all 8 data channels.
pub async fn authorize_channel_subscription(
    state: &AppState,
    auth: &WsAuthState,
    channel: WsChannel,
) -> Result<(), WsAuthError> {
    if auth.ctx.is_platform_admin {
        return Ok(());
    }

    match channel {
        WsChannel::UserNotifications { user_id } => {
            if auth.ctx.user_id == Some(user_id) {
                Ok(())
            } else {
                Err(WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Notifications channel is strictly self-scoped",
                ))
            }
        }

        WsChannel::ClinicComplianceAlerts { clinic_id } => {
            if auth.role == ActorRole::Admin && auth.ctx.clinic_ids.contains(&clinic_id) {
                Ok(())
            } else {
                Err(WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Compliance alerts channel is restricted to Clinic Admins",
                ))
            }
        }

        WsChannel::DoctorQueue { doctor_id } => {
            if auth.role == ActorRole::Doctor && auth.ctx.doctor_id == Some(doctor_id) {
                return Ok(());
            }
            if auth.role == ActorRole::Admin {
                let mut tx = state.db.begin_tx(&auth.ctx).await.map_err(|_| {
                    WsAuthError::new(WsErrorCode::RebacForbidden, "Failed to verify doctor scope")
                })?;
                let clinics = admission_repo::lookup_doctor_clinic_ids(&mut tx, doctor_id)
                    .await
                    .unwrap_or_default();
                let _ = tx.rollback().await;
                if clinics.iter().any(|cid| auth.ctx.clinic_ids.contains(cid)) {
                    return Ok(());
                }
            }
            Err(WsAuthError::new(
                WsErrorCode::RebacForbidden,
                "Doctor queue channel is strictly scoped to the assigned doctor",
            ))
        }

        WsChannel::BranchTriageBoard { branch_id } => {
            if !matches!(
                auth.role,
                ActorRole::Nurse | ActorRole::Doctor | ActorRole::Admin
            ) {
                return Err(WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Triage board channel requires Nurse, Doctor, or Admin role",
                ));
            }
            verify_branch_membership(state, &auth.ctx, branch_id).await
        }

        WsChannel::BranchRoomBoard { branch_id } => {
            if !matches!(
                auth.role,
                ActorRole::Receptionist | ActorRole::Nurse | ActorRole::Doctor | ActorRole::Admin
            ) {
                return Err(WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Room board channel requires Receptionist, Nurse, Doctor, or Admin role",
                ));
            }
            verify_branch_membership(state, &auth.ctx, branch_id).await
        }

        WsChannel::WaitingRoom { appointment_id } => {
            let mut tx = state.db.begin_tx(&auth.ctx).await.map_err(|_| {
                WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Failed to verify appointment scope",
                )
            })?;
            let appt = appointment_repo::get_appointment_raw(&mut tx, appointment_id)
                .await
                .ok()
                .flatten();
            let Some(appt) = appt else {
                let _ = tx.rollback().await;
                return Err(WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Not authorized for this waiting room channel",
                ));
            };
            let allowed = match auth.role {
                ActorRole::Patient => {
                    patient_can_subscribe_to_target(&mut tx, auth.ctx.patient_id, appt.patient_id)
                        .await
                }
                ActorRole::Doctor => {
                    auth.ctx.clinic_ids.contains(&appt.clinic_id)
                        && auth.ctx.doctor_id == Some(appt.doctor_id)
                }
                ActorRole::Nurse | ActorRole::Receptionist | ActorRole::Admin => {
                    auth.ctx.clinic_ids.contains(&appt.clinic_id)
                }
                ActorRole::BillingSpecialist | ActorRole::Guest => false,
            };
            let _ = tx.rollback().await;
            if allowed {
                Ok(())
            } else {
                Err(WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Not authorized to subscribe to this appointment waiting room",
                ))
            }
        }

        WsChannel::VideoSession { session_id } => {
            if auth.role == ActorRole::Guest {
                return if auth.ctx.video_session_id == Some(session_id) {
                    Ok(())
                } else {
                    Err(WsAuthError::new(
                        WsErrorCode::RebacForbidden,
                        "Guest session is strictly scoped to its invited video session",
                    ))
                };
            }
            let mut tx = state.db.begin_tx(&auth.ctx).await.map_err(|_| {
                WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Failed to verify video session",
                )
            })?;
            let scope = admission_repo::lookup_video_session_scope(&mut tx, session_id)
                .await
                .ok()
                .flatten();
            let Some((clinic_id, patient_id, doctor_id)) = scope else {
                let _ = tx.rollback().await;
                return Err(WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Not authorized for this video session channel",
                ));
            };
            let res = check_clinical_triplet(&mut tx, auth, clinic_id, patient_id, doctor_id).await;
            let _ = tx.rollback().await;
            res
        }

        WsChannel::FollowUpChat { encounter_id } => {
            let mut tx = state.db.begin_tx(&auth.ctx).await.map_err(|_| {
                WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Failed to verify encounter scope",
                )
            })?;
            let scope = admission_repo::lookup_encounter_scope(&mut tx, encounter_id)
                .await
                .ok()
                .flatten();
            let Some((clinic_id, patient_id, doctor_id)) = scope else {
                let _ = tx.rollback().await;
                return Err(WsAuthError::new(
                    WsErrorCode::RebacForbidden,
                    "Not authorized for this follow-up channel",
                ));
            };
            let res = check_clinical_triplet(&mut tx, auth, clinic_id, patient_id, doctor_id).await;
            let _ = tx.rollback().await;
            res
        }
    }
}

async fn verify_branch_membership(
    state: &AppState,
    ctx: &RequestContext,
    branch_id: Uuid,
) -> Result<(), WsAuthError> {
    let mut tx = state.db.begin_tx(ctx).await.map_err(|_| {
        WsAuthError::new(WsErrorCode::RebacForbidden, "Failed to verify branch scope")
    })?;
    let clinic_id = admission_repo::lookup_branch_clinic_id(&mut tx, branch_id)
        .await
        .ok()
        .flatten();
    let _ = tx.rollback().await;

    if clinic_id.is_some_and(|cid| ctx.clinic_ids.contains(&cid)) {
        Ok(())
    } else {
        Err(WsAuthError::new(
            WsErrorCode::RebacForbidden,
            "Not authorized to subscribe to this clinic branch",
        ))
    }
}

async fn patient_can_subscribe_to_target(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    primary_patient_id: Option<Uuid>,
    target_patient_id: Uuid,
) -> bool {
    let Some(pid) = primary_patient_id else {
        return false;
    };
    if pid == target_patient_id {
        return true;
    }
    rebac_repo::patient_can_access_target(tx, pid, target_patient_id)
        .await
        .unwrap_or(false)
}

async fn check_clinical_triplet(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &WsAuthState,
    clinic_id: Uuid,
    patient_id: Uuid,
    doctor_id: Uuid,
) -> Result<(), WsAuthError> {
    let allowed = match auth.role {
        ActorRole::Patient => {
            patient_can_subscribe_to_target(tx, auth.ctx.patient_id, patient_id).await
        }
        ActorRole::Doctor => {
            auth.ctx.clinic_ids.contains(&clinic_id) && auth.ctx.doctor_id == Some(doctor_id)
        }
        ActorRole::Admin => auth.ctx.clinic_ids.contains(&clinic_id),
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        Err(WsAuthError::new(
            WsErrorCode::RebacForbidden,
            "Not authorized to subscribe to this clinical channel",
        ))
    }
}
