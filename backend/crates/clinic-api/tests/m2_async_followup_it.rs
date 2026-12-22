mod common;

use axum::http::{Method, StatusCode};
use chrono::Utc;
use clinic_api::{build_router, state::AppState};
use clinic_domain::consultations_media::realtime::{event_types, WsChannel, WsEventEnvelope};
use clinic_domain::shared::auth::{AccessTokenClaims, ActorRole};
use clinic_infra::db::RlsDb;
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message};
use uuid::Uuid;

async fn spawn_in_memory_ws_server() -> (String, AppState) {
    let lazy_pool = PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(100))
        .connect_lazy("postgres://clinic_api_user:dev@127.0.0.1:1/smart_clinic")
        .expect("valid lazy pool URL");
    let state = AppState::for_test(RlsDb::new(lazy_pool));
    let app = build_router(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local_addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    (format!("ws://127.0.0.1:{}/ws/v1", addr.port()), state)
}

fn mint_platform_admin_jwt(state: &AppState, user_id: Uuid) -> String {
    let now = Utc::now().timestamp();
    let claims = AccessTokenClaims {
        sub: user_id,
        sid: Uuid::now_v7(),
        jti: Uuid::now_v7(),
        role: ActorRole::Admin,
        clinic_ids: vec![],
        patient_id: None,
        doctor_id: None,
        is_platform_admin: true,
        mfa: true,
        iss: state.tokens.issuer().to_string(),
        iat: now,
        exp: now + 900,
    };
    state.tokens.mint_access_token(&claims).expect("mint jwt")
}

async fn recv_json<S>(stream: &mut S) -> Value
where
    S: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let msg = tokio::time::timeout(std::time::Duration::from_secs(3), stream.next())
        .await
        .expect("timed out waiting for ws frame")
        .expect("stream ended")
        .expect("ws frame error");
    match msg {
        Message::Text(txt) => serde_json::from_str(&txt).expect("valid json frame"),
        other => panic!("expected text frame, got {other:?}"),
    }
}

/// Offline / in-memory test verifying `follow_up.{encounterId}` subscription, live delivery,
/// unsubscribed command rejection, and bounded `last_event_id` replay.
#[tokio::test]
async fn follow_up_ws_channel_enforces_subscription_live_delivery_and_replay() {
    let (ws_url, state) = spawn_in_memory_ws_server().await;
    let admin_uid = Uuid::now_v7();
    let token = mint_platform_admin_jwt(&state, admin_uid);
    let encounter_id = Uuid::now_v7();
    let ch = WsChannel::FollowUpChat { encounter_id };
    let ch_addr = ch.address();

    let mut req = ws_url.clone().into_client_request().expect("ws req");
    req.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        format!("agy.v1, bearer.{token}").parse().unwrap(),
    );
    let (mut ws, _) = tokio_tungstenite::connect_async(req)
        .await
        .expect("ws connect");
    let auth_frame = recv_json(&mut ws).await;
    assert_eq!(auth_frame["event_type"], "auth.authenticated");

    // Sending follow_up.send BEFORE subscribing must fail with REBAC_FORBIDDEN
    ws.send(Message::Text(
        json!({
            "event_type": "follow_up.send",
            "channel": ch_addr,
            "client_message_id": Uuid::now_v7(),
            "body": "Unauthorized before subscribe",
        })
        .to_string(),
    ))
    .await
    .unwrap();
    let err_frame = recv_json(&mut ws).await;
    assert_eq!(err_frame["event_type"], "ws.error");
    assert_eq!(err_frame["code"], "REBAC_FORBIDDEN");

    // Subscribe to follow_up.{encounterId}
    ws.send(Message::Text(
        json!({ "event_type": "channel.subscribe", "channel": ch_addr }).to_string(),
    ))
    .await
    .unwrap();
    let sub_ack = recv_json(&mut ws).await;
    assert_eq!(sub_ack["event_type"], "channel.subscribed");
    assert_eq!(sub_ack["replayed_count"], 0);

    // Live broadcast of follow_up.message
    let ev1 = WsEventEnvelope::new(
        ch,
        event_types::FOLLOW_UP_MESSAGE,
        None,
        json!({
            "id": Uuid::now_v7(),
            "encounter_id": encounter_id,
            "sender_user_id": admin_uid,
            "sender_role": "Patient",
            "body": "Feeling much better today",
            "sent_at": Utc::now().to_rfc3339(),
            "remaining_patient_messages": 9,
        }),
    );
    state.realtime.publish(ev1.clone()).await;
    let live1 = recv_json(&mut ws).await;
    assert_eq!(live1["event_id"], ev1.event_id.to_string());
    assert_eq!(live1["event_type"], "follow_up.message");

    // Disconnect, publish read receipt + reply while offline, then reconnect with last_event_id
    let _ = ws.close(None).await;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let ev2 = WsEventEnvelope::new(
        ch,
        event_types::FOLLOW_UP_READ_RECEIPT,
        None,
        json!({
            "encounter_id": encounter_id,
            "reader_user_id": Uuid::now_v7(),
            "read_at": Utc::now().to_rfc3339(),
        }),
    );
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    let ev3 = WsEventEnvelope::new(
        ch,
        event_types::FOLLOW_UP_MESSAGE,
        None,
        json!({
            "id": Uuid::now_v7(),
            "encounter_id": encounter_id,
            "sender_user_id": Uuid::now_v7(),
            "sender_role": "Doctor",
            "body": "Great to hear, finish the 5-day course.",
            "sent_at": Utc::now().to_rfc3339(),
            "remaining_patient_messages": 9,
        }),
    );
    state.realtime.publish(ev2.clone()).await;
    state.realtime.publish(ev3.clone()).await;

    let mut req2 = ws_url.into_client_request().expect("ws2 req");
    req2.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        format!("agy.v1, bearer.{token}").parse().unwrap(),
    );
    let (mut ws2, _) = tokio_tungstenite::connect_async(req2)
        .await
        .expect("ws2 connect");
    let _ = recv_json(&mut ws2).await;

    ws2.send(Message::Text(
        json!({
            "event_type": "channel.subscribe",
            "channel": ch_addr,
            "last_event_id": ev1.event_id.to_string(),
        })
        .to_string(),
    ))
    .await
    .unwrap();
    let r1 = recv_json(&mut ws2).await;
    let r2 = recv_json(&mut ws2).await;
    let sub2 = recv_json(&mut ws2).await;
    assert_eq!(r1["event_id"], ev2.event_id.to_string());
    assert_eq!(r2["event_id"], ev3.event_id.to_string());
    assert_eq!(sub2["event_type"], "channel.subscribed");
    assert_eq!(sub2["replayed_count"], 2);
}

/// Live PG16 (`NOBYPASSRLS`) + Redis 7 test covering Async E-Visit SLA, attachments,
/// doctor respond -> atomic Encounter creation, cancel FSM, and follow-up message/window caps.
#[tokio::test]
async fn async_evisit_and_follow_up_limits_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };
    let fix = h.create_clinic_fixture("async-fu").await;
    let clinic_hdr = fix.clinic_id.to_string();
    let doctor_tok = h.login(&fix.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();

    let sfx = unique_suffix();
    let p_auth = h
        .register_and_verify_patient(
            Some(&format!("pat.async.{sfx}@test.local")),
            None,
            "Async Patient",
        )
        .await;
    let p_tok = p_auth["access_token"].as_str().unwrap().to_string();
    let p_id = Uuid::parse_str(p_auth["user"]["patient_id"].as_str().unwrap()).unwrap();
    h.sign_all_pending_consents(&p_tok, p_id).await;

    let other_auth = h
        .register_and_verify_patient(
            Some(&format!("pat.other.{sfx}@test.local")),
            None,
            "Other Patient",
        )
        .await;
    let other_tok = other_auth["access_token"].as_str().unwrap().to_string();

    // 1. Upload & link a patient photo attachment
    let presign = h
        .request(
            Method::POST,
            "/api/v1/attachments/presign-upload",
            Some(&p_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "category": "SymptomPhoto",
                "file_name": "rash.jpg",
                "mime_type": "image/jpeg",
                "file_size_bytes": 24576,
                "sha256_checksum": "a".repeat(64),
                "patient_id": p_id,
            })),
        )
        .await;
    assert_eq!(presign.status, StatusCode::OK, "presign: {}", presign.body);
    let att_id = Uuid::parse_str(presign.body["attachment_id"].as_str().unwrap()).unwrap();

    // 2. Submit Severe Async E-Visit with idempotency key (SLA = 4h)
    let idem_key = format!("async-idem-{}", Uuid::now_v7());
    let submit = h
        .request(
            Method::POST,
            "/api/v1/async-consultations",
            Some(&p_tok),
            &[("Idempotency-Key", &idem_key)],
            Some(json!({
                "clinic_id": fix.clinic_id,
                "branch_id": fix.branch_id,
                "department_id": fix.department_id,
                "doctor_id": fix.doctor_id,
                "chief_complaint": "Spreading skin rash",
                "symptom_description": "Itchy red rash on right forearm spreading since yesterday.",
                "symptom_duration": "24 hours",
                "severity": "Severe",
                "attachment_ids": [att_id],
            })),
        )
        .await;
    assert_eq!(
        submit.status,
        StatusCode::CREATED,
        "submit: {}",
        submit.body
    );
    let async_id = Uuid::parse_str(submit.body["id"].as_str().unwrap()).unwrap();
    assert_eq!(submit.body["status"], "Submitted");
    let submitted_at =
        chrono::DateTime::parse_from_rfc3339(submit.body["submitted_at"].as_str().unwrap())
            .unwrap();
    let sla_due_at =
        chrono::DateTime::parse_from_rfc3339(submit.body["sla_due_at"].as_str().unwrap()).unwrap();
    assert_eq!((sla_due_at - submitted_at).num_hours(), 4);

    // Idempotent retry returns the same async consultation ID
    let retry = h
        .request(
            Method::POST,
            "/api/v1/async-consultations",
            Some(&p_tok),
            &[("Idempotency-Key", &idem_key)],
            Some(json!({
                "clinic_id": fix.clinic_id,
                "branch_id": fix.branch_id,
                "department_id": fix.department_id,
                "doctor_id": fix.doctor_id,
                "chief_complaint": "Spreading skin rash",
                "symptom_description": "Itchy red rash on right forearm spreading since yesterday.",
                "severity": "Severe",
                "attachment_ids": [],
            })),
        )
        .await;
    assert_eq!(retry.status, StatusCode::CREATED);
    assert_eq!(retry.body["id"], async_id.to_string());

    // Cross-patient isolation: unrelated patient cannot read this E-Visit
    let cross_get = h
        .request(
            Method::GET,
            &format!("/api/v1/async-consultations/{async_id}"),
            Some(&other_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(cross_get.status, StatusCode::NOT_FOUND);

    // Doctor lists queue and responds -> Completed (atomically creates AsyncEVisit Encounter)
    let doc_list = h
        .request(
            Method::GET,
            "/api/v1/async-consultations?assigned_to=me&status=Submitted",
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(
        doc_list.status,
        StatusCode::OK,
        "doc_list: {}",
        doc_list.body
    );
    assert_eq!(doc_list.body["data"].as_array().unwrap().len(), 1);

    let respond = h
        .request(
            Method::POST,
            &format!("/api/v1/async-consultations/{async_id}/respond"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "doctor_response": "Apply topical hydrocortisone 1% twice daily for 5 days and monitor.",
                "next_status": "Completed",
            })),
        )
        .await;
    assert_eq!(respond.status, StatusCode::OK, "respond: {}", respond.body);
    assert_eq!(respond.body["status"], "Completed");
    assert!(respond.body["completed_at"].is_string());

    // Patient fetches GET /async-consultations/{id} and sees doctor's response
    let pat_detail = h
        .request(
            Method::GET,
            &format!("/api/v1/async-consultations/{async_id}"),
            Some(&p_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(pat_detail.status, StatusCode::OK);
    assert_eq!(pat_detail.body["status"], "Completed");
    assert!(pat_detail.body["doctor_response"]
        .as_str()
        .unwrap()
        .contains("hydrocortisone"));

    // Cannot cancel once completed (422)
    let bad_cancel = h
        .request(
            Method::POST,
            &format!("/api/v1/async-consultations/{async_id}/cancel"),
            Some(&p_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(bad_cancel.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Submit a second pending E-Visit & cancel cleanly
    let submit2 = h
        .request(
            Method::POST,
            "/api/v1/async-consultations",
            Some(&p_tok),
            &[],
            Some(json!({
                "clinic_id": fix.clinic_id,
                "branch_id": fix.branch_id,
                "doctor_id": fix.doctor_id,
                "chief_complaint": "Mild seasonal allergy",
                "symptom_description": "Occasional sneezing in the morning for two days.",
                "severity": "Mild",
            })),
        )
        .await;
    assert_eq!(submit2.status, StatusCode::CREATED);
    let async2_id = submit2.body["id"].as_str().unwrap();
    let cancel2 = h
        .request(
            Method::POST,
            &format!("/api/v1/async-consultations/{async2_id}/cancel"),
            Some(&p_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(cancel2.status, StatusCode::OK);
    assert_eq!(cancel2.body["status"], "Cancelled");

    // 3. Follow-Up Thread Limits & AEAD Messages on the atomically created AsyncEVisit Encounter
    let enc_id: Uuid =
        sqlx::query_scalar("SELECT id FROM encounters WHERE async_consultation_id = $1")
            .bind(async_id)
            .fetch_one(&h.owner_pool)
            .await
            .expect("encounter created by respond");

    // Set message cap to 2 to verify exact quota enforcement cleanly
    sqlx::query("UPDATE encounters SET follow_up_message_limit = 2 WHERE id = $1")
        .bind(enc_id)
        .execute(&h.owner_pool)
        .await
        .unwrap();

    for idx in 1..=2 {
        let send = h
            .request(
                Method::POST,
                &format!("/api/v1/encounters/{enc_id}/follow-up-messages"),
                Some(&p_tok),
                &[],
                Some(json!({ "body": format!("Follow-up question #{idx}") })),
            )
            .await;
        assert_eq!(send.status, StatusCode::CREATED, "msg {idx}: {}", send.body);
    }

    // 3rd patient message MUST fail with 422 (message limit reached)
    let over_cap = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/follow-up-messages"),
            Some(&p_tok),
            &[],
            Some(json!({ "body": "Message #3 exceeds cap" })),
        )
        .await;
    assert_eq!(over_cap.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Doctor inbox shows unread_count == 2 and remaining_patient_messages == 0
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
    assert_eq!(inbox.body["data"][0]["unread_count"], 2);
    assert_eq!(inbox.body["data"][0]["remaining_patient_messages"], 0);

    // Doctor can still reply within active window, and mark patient messages read (204)
    let doc_reply = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/follow-up-messages"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "body": "Yes, safe to apply after showering." })),
        )
        .await;
    assert_eq!(
        doc_reply.status,
        StatusCode::CREATED,
        "doc_reply: {}",
        doc_reply.body
    );

    let mark_read = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/follow-up-messages/read"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(mark_read.status, StatusCode::NO_CONTENT);

    let inbox_after = h
        .request(
            Method::GET,
            "/api/v1/doctors/me/follow-up-threads",
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(inbox_after.body["data"][0]["unread_count"], 0);

    let msgs = h
        .request(
            Method::GET,
            &format!("/api/v1/encounters/{enc_id}/follow-up-messages"),
            Some(&p_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(msgs.status, StatusCode::OK);
    assert_eq!(msgs.body["data"].as_array().unwrap().len(), 3);
    assert_eq!(msgs.body["remaining_patient_messages"], 0);

    // Expire window -> both Patient and Doctor sends MUST fail with 422
    sqlx::query(
        "UPDATE encounters SET follow_up_chat_expires_at = now() - INTERVAL '2 minutes' WHERE id = $1",
    )
    .bind(enc_id)
    .execute(&h.owner_pool)
    .await
    .unwrap();

    let expired_doc = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/follow-up-messages"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "body": "Late doctor note" })),
        )
        .await;
    assert_eq!(expired_doc.status, StatusCode::UNPROCESSABLE_ENTITY);
}
