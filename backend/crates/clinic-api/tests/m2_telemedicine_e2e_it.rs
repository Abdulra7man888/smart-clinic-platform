mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use chrono::{Duration, Utc};
use clinic_infra::adapters::livekit::HmacLiveKitAdapter;
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use tower::ServiceExt;
use uuid::Uuid;

/// Cross-slice Milestone 2 E2E test:
/// Triage -> Check-in -> Admit -> LiveKit Token + Signed Webhook -> Guest Invite & Join ->
/// Session End (opens 7-day follow-up window) -> Post-Visit Follow-Up Chat on admitted Encounter.
#[tokio::test]
async fn milestone2_triage_admit_livekit_guest_and_followup_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };
    let fix = h.create_clinic_fixture("m2-full").await;
    let clinic_hdr = fix.clinic_id.to_string();
    let doctor_tok = h.login(&fix.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let target_date = (Utc::now() + Duration::days(4)).date_naive();
    h.seed_daily_template(&fix, target_date).await;

    let sfx = unique_suffix();
    let p_auth = h
        .register_and_verify_patient(
            Some(&format!("pat.m2full.{sfx}@test.local")),
            None,
            "Full M2 Patient",
        )
        .await;
    let p_tok = p_auth["access_token"].as_str().unwrap().to_string();
    let p_id = Uuid::parse_str(p_auth["user"]["patient_id"].as_str().unwrap()).unwrap();
    h.sign_all_pending_consents(&p_tok, p_id).await;

    let slots = h
        .request(
            Method::GET,
            &format!(
                "/api/v1/discovery/doctors/{}/slots?branch_id={}&visit_type=Video&date_from={target_date}&date_to={target_date}",
                fix.doctor_id, fix.branch_id
            ),
            None,
            &[],
            None,
        )
        .await;
    let start_at = slots.body["slots"][0]["start_at"].as_str().unwrap();
    let ck = h
        .request(
            Method::POST,
            "/api/v1/appointments/checkout",
            Some(&p_tok),
            &[("Idempotency-Key", &format!("m2-ck-{}", Uuid::now_v7()))],
            Some(json!({
                "clinic_id": fix.clinic_id,
                "branch_id": fix.branch_id,
                "doctor_id": fix.doctor_id,
                "visit_type": "Video",
                "scheduled_start_at": start_at,
            })),
        )
        .await;
    assert_eq!(ck.status, StatusCode::CREATED);
    let appt_id = Uuid::parse_str(ck.body["appointment"]["id"].as_str().unwrap()).unwrap();
    let inv_id = ck.body["invoice"]["id"].as_str().unwrap();
    let total = ck.body["invoice"]["patient_responsibility_amount"]
        .as_f64()
        .unwrap();
    let pay = h
        .request(
            Method::POST,
            &format!("/api/v1/invoices/{inv_id}/payments"),
            Some(&p_tok),
            &[("Idempotency-Key", &format!("m2-pay-{}", Uuid::now_v7()))],
            Some(json!({
                "payment_method": "Mada",
                "amount": total,
                "gateway_source_token": "tok_test_mada_ok",
            })),
        )
        .await;
    assert_eq!(pay.status, StatusCode::CREATED);

    let triage = h
        .request(
            Method::POST,
            &format!("/api/v1/appointments/{appt_id}/triage"),
            Some(&p_tok),
            &[],
            Some(json!({
                "chief_complaint": "Follow-up blood pressure review",
                "symptom_severity": "Moderate",
                "questionnaire_responses": { "headache": false },
                "bp_systolic": 124,
                "bp_diastolic": 78,
            })),
        )
        .await;
    assert_eq!(
        triage.status,
        StatusCode::CREATED,
        "triage: {}",
        triage.body
    );

    let checkin = h
        .request(
            Method::POST,
            &format!("/api/v1/appointments/{appt_id}/check-in"),
            Some(&p_tok),
            &[],
            Some(json!({ "device_check_passed": true })),
        )
        .await;
    assert_eq!(checkin.status, StatusCode::OK);

    // Admit -> spawns Encounter + VideoSession + LiveKit credentials
    let admit = h
        .request(
            Method::POST,
            &format!("/api/v1/appointments/{appt_id}/admit"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(admit.status, StatusCode::OK, "admit: {}", admit.body);
    let enc_id = Uuid::parse_str(admit.body["encounter"]["id"].as_str().unwrap()).unwrap();
    let vs_id = Uuid::parse_str(admit.body["video_session"]["id"].as_str().unwrap()).unwrap();
    let room_name = admit.body["video_session"]["livekit_room_name"]
        .as_str()
        .unwrap()
        .to_string();

    // Invite Interpreter Guest & join via SCR-006 public endpoint
    let inv = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs_id}/participants/invite"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "participant_role": "Interpreter",
                "display_name": "Nadia Interpreter",
                "expires_in_minutes": 30,
            })),
        )
        .await;
    assert_eq!(inv.status, StatusCode::CREATED);
    let raw_token = inv.body["invite_url"]
        .as_str()
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap();
    let join = h
        .request(
            Method::POST,
            &format!("/api/v1/public/guest-invites/{raw_token}/join"),
            None,
            &[],
            Some(json!({
                "display_name": "Nadia Interpreter",
                "privacy_consent_accepted": true,
                "connection_mode": "Video",
            })),
        )
        .await;
    assert_eq!(join.status, StatusCode::OK, "join: {}", join.body);
    assert!(join.body["livekit_token"].is_string());

    // Signed LiveKit room_started webhook activates session (exact raw bytes for SHA-256)
    let wh_body = serde_json::to_vec(&json!({
        "id": format!("ev-{}", Uuid::now_v7()),
        "event": "room_started",
        "room": { "name": room_name },
    }))
    .unwrap();
    let adapter = HmacLiveKitAdapter::new(
        h.state.config.livekit_api_key.clone(),
        h.state.config.livekit_api_secret.clone(),
    );
    let sig = adapter
        .sign_webhook_body(&wh_body, 300)
        .expect("sign webhook");
    let wh = h
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/webhooks/livekit")
                .header("Content-Type", "application/webhook+json")
                .header("Authorization", format!("Bearer {sig}"))
                .body(Body::from(wh_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(wh.status(), StatusCode::OK);

    // Doctor ends session -> opens 7-day follow-up window on Encounter
    let end = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs_id}/end"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(end.status, StatusCode::OK, "end: {}", end.body);
    assert_eq!(end.body["status"], "Ended");

    // Patient sends follow-up question on the admitted Encounter (7-day window opened on session end)
    let fu = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/follow-up-messages"),
            Some(&p_tok),
            &[],
            Some(json!({ "body": "Should I take the morning dose with food?" })),
        )
        .await;
    assert_eq!(fu.status, StatusCode::CREATED, "fu: {}", fu.body);

    // Doctor sees the active follow-up thread in inbox with 1 unread message
    let inbox = h
        .request(
            Method::GET,
            "/api/v1/doctors/me/follow-up-threads",
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(inbox.status, StatusCode::OK, "inbox: {}", inbox.body);
    assert_eq!(inbox.body["data"][0]["encounter_id"], enc_id.to_string());
    assert_eq!(inbox.body["data"][0]["unread_count"], 1);
}
