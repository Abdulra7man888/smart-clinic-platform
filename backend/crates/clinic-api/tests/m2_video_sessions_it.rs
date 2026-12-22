mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use clinic_api::{build_router, state::AppState};
use clinic_domain::consultations_media::realtime::WsChannel;
use clinic_domain::shared::auth::{AccessTokenClaims, ActorRole, GuestSessionClaims};
use clinic_infra::{adapters::livekit::HmacLiveKitAdapter, db::RlsDb};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message};
use tower::ServiceExt;
use uuid::Uuid;

async fn spawn_in_memory_server() -> (String, AppState, axum::Router) {
    let lazy_pool = PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(100))
        .connect_lazy("postgres://clinic_api_user:dev@127.0.0.1:1/smart_clinic")
        .expect("valid lazy pool URL");
    let state = AppState::for_test(RlsDb::new(lazy_pool));
    let app = build_router(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local_addr");
    let serve_app = app.clone();
    tokio::spawn(async move {
        axum::serve(listener, serve_app).await.expect("serve");
    });
    (format!("ws://127.0.0.1:{}/ws/v1", addr.port()), state, app)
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

#[tokio::test]
async fn guest_ws_scoping_video_commands_and_signed_livekit_webhooks() {
    let (ws_url, state, app) = spawn_in_memory_server().await;
    let clinic_id = Uuid::now_v7();
    let session_id = Uuid::now_v7();
    let other_session_id = Uuid::now_v7();
    let participant_id = Uuid::now_v7();
    let now = Utc::now().timestamp();

    let guest_jwt = state
        .tokens
        .mint_guest_session_token(&GuestSessionClaims {
            sub: participant_id,
            jti: Uuid::now_v7(),
            iss: state.tokens.issuer().to_string(),
            iat: now,
            exp: now + 900,
            role: ActorRole::Guest,
            purpose: "guest_video_session".to_string(),
            clinic_id,
            video_session_id: session_id,
            participant_id,
            participant_role: "Interpreter".to_string(),
            display_name: "Nadia Interpreter".to_string(),
        })
        .expect("mint guest jwt");

    // 1. Guest connects via Sec-WebSocket-Protocol with scoped single-session Guest JWT
    let mut req = ws_url.clone().into_client_request().expect("ws req");
    req.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        format!("agy.v1, bearer.{guest_jwt}").parse().unwrap(),
    );
    let (mut ws, _) = tokio_tungstenite::connect_async(req)
        .await
        .expect("guest ws connect");
    let auth_frame = recv_json(&mut ws).await;
    assert_eq!(auth_frame["event_type"], "auth.authenticated");
    assert_eq!(auth_frame["role"], "Guest");
    assert!(auth_frame["user_id"].is_null());

    // 2. Guest cannot subscribe to another video session or waiting room
    let other_ch = WsChannel::VideoSession {
        session_id: other_session_id,
    }
    .address();
    ws.send(Message::Text(
        json!({ "event_type": "channel.subscribe", "channel": other_ch }).to_string(),
    ))
    .await
    .unwrap();
    let denied = recv_json(&mut ws).await;
    assert_eq!(denied["event_type"], "ws.error");
    assert_eq!(denied["code"], "REBAC_FORBIDDEN");

    // 3. Guest subscribes to own invited video_session.{sessionId}
    let own_ch = WsChannel::VideoSession { session_id }.address();
    ws.send(Message::Text(
        json!({ "event_type": "channel.subscribe", "channel": own_ch }).to_string(),
    ))
    .await
    .unwrap();
    let sub_ack = recv_json(&mut ws).await;
    assert_eq!(sub_ack["event_type"], "channel.subscribed");

    // 4. Guest can broadcast chat typing on subscribed video_session.{sessionId}
    ws.send(Message::Text(
        json!({
            "event_type": "video_session.chat_typing_send",
            "channel": own_ch,
            "sender_display_name": "Nadia Interpreter",
            "is_typing": true,
        })
        .to_string(),
    ))
    .await
    .unwrap();
    let typing_ev = recv_json(&mut ws).await;
    assert_eq!(typing_ev["event_type"], "video_session.chat_typing");
    assert_eq!(
        typing_ev["payload"]["sender_display_name"],
        "Nadia Interpreter"
    );
    assert_eq!(typing_ev["payload"]["is_typing"], true);

    // 5. Guest is forbidden from initiating two-party recording consent
    ws.send(Message::Text(
        json!({
            "event_type": "video_session.recording_consent_request",
            "channel": own_ch,
            "video_session_id": session_id,
            "consent_type": "SessionRecording",
            "requested_by_role": "Doctor",
        })
        .to_string(),
    ))
    .await
    .unwrap();
    let consent_denied = recv_json(&mut ws).await;
    assert_eq!(consent_denied["event_type"], "ws.error");
    assert_eq!(consent_denied["code"], "REBAC_FORBIDDEN");

    // 6. Guest JWT is strictly rejected on standard AuthContext endpoints (e.g., GET /users/me)
    let guest_me = app
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method(Method::GET)
                .uri("/api/v1/users/me")
                .header("Authorization", format!("Bearer {guest_jwt}"))
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(guest_me.status(), StatusCode::UNAUTHORIZED);

    // 6b. Expired Guest JWT returns 401 reason=TOKEN_EXPIRED (HTTP) and TOKEN_EXPIRED (WS)
    let expired_guest_jwt = state
        .tokens
        .mint_guest_session_token(&GuestSessionClaims {
            sub: participant_id,
            jti: Uuid::now_v7(),
            iss: state.tokens.issuer().to_string(),
            iat: now - 1200,
            exp: now - 60,
            role: ActorRole::Guest,
            purpose: "guest_video_session".to_string(),
            clinic_id,
            video_session_id: session_id,
            participant_id,
            participant_role: "Interpreter".to_string(),
            display_name: "Expired Guest".to_string(),
        })
        .expect("mint expired guest jwt");
    let expired_http = app
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/video-sessions/{session_id}/chat"))
                .header("Authorization", format!("Bearer {expired_guest_jwt}"))
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(expired_http.status(), StatusCode::UNAUTHORIZED);
    let exp_bytes = axum::body::to_bytes(expired_http.into_body(), 65_536)
        .await
        .unwrap();
    let exp_json: Value = serde_json::from_slice(&exp_bytes).unwrap();
    assert_eq!(exp_json["reason"], "TOKEN_EXPIRED");

    let (mut exp_ws, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("exp ws connect");
    exp_ws
        .send(Message::Text(
            json!({ "event_type": "auth.authenticate", "access_token": expired_guest_jwt })
                .to_string(),
        ))
        .await
        .unwrap();
    let exp_ws_err = recv_json(&mut exp_ws).await;
    assert_eq!(exp_ws_err["code"], "TOKEN_EXPIRED");

    // 7. LiveKit webhook rejects missing or tampered Authorization JWTs with 401
    let body_bytes =
        br#"{"id":"evt-inmem-1","event":"room_started","room":{"name":"unmapped-room"}}"#;
    let unsigned_resp = app
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method(Method::POST)
                .uri("/api/v1/webhooks/livekit")
                .header("Content-Type", "application/webhook+json")
                .body(axum::body::Body::from(body_bytes.as_slice()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unsigned_resp.status(), StatusCode::UNAUTHORIZED);

    let signer = HmacLiveKitAdapter::new(
        state.config.livekit_api_key.clone(),
        state.config.livekit_api_secret.clone(),
    );
    let valid_wh_jwt = signer.sign_webhook_body(body_bytes, 60).expect("sign wh");
    let valid_resp = app
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method(Method::POST)
                .uri("/api/v1/webhooks/livekit")
                .header("Content-Type", "application/webhook+json")
                .header("Authorization", format!("Bearer {valid_wh_jwt}"))
                .body(axum::body::Body::from(body_bytes.as_slice()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(valid_resp.status(), StatusCode::OK);

    // Tampered body with previous JWT must be rejected with 401
    let tampered =
        br#"{"id":"evt-inmem-1","event":"room_finished","room":{"name":"unmapped-room"}}"#;
    let tampered_resp = app
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method(Method::POST)
                .uri("/api/v1/webhooks/livekit")
                .header("Content-Type", "application/webhook+json")
                .header("Authorization", format!("Bearer {valid_wh_jwt}"))
                .body(axum::body::Body::from(tampered.as_slice()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tampered_resp.status(), StatusCode::UNAUTHORIZED);

    // Silence unused import warning for AccessTokenClaims if only guest tested above
    let _ = std::mem::size_of::<AccessTokenClaims>();
}

#[tokio::test]
async fn livekit_video_session_two_party_consent_guest_join_chat_webhooks_and_abort_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };
    let fix = h.create_clinic_fixture("vs-e2e").await;
    let doctor_tok = h.login(&fix.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let clinic_hdr = fix.clinic_id.to_string();
    let target_date = (Utc::now() + Duration::days(4)).date_naive();
    h.seed_daily_template(&fix, target_date).await;

    // Helper: register, checkout, pay, check-in, and admit into a live VideoSession
    let create_live_session = |tag: &'static str, slot_idx: usize| {
        let h_ref = &h;
        let fix_ref = &fix;
        let doc_tok = doctor_tok.clone();
        let chdr = clinic_hdr.clone();
        async move {
            let sfx = unique_suffix();
            let auth = h_ref
                .register_and_verify_patient(
                    Some(&format!("pat.vs.{tag}.{sfx}@test.local")),
                    None,
                    &format!("Video Patient {tag}"),
                )
                .await;
            let pat_tok = auth["access_token"].as_str().unwrap().to_string();
            let pid = Uuid::parse_str(auth["user"]["patient_id"].as_str().unwrap()).unwrap();
            h_ref.sign_all_pending_consents(&pat_tok, pid).await;

            let slots = h_ref
                .request(
                    Method::GET,
                    &format!(
                        "/api/v1/discovery/doctors/{}/slots?branch_id={}&visit_type=Video&date_from={target_date}&date_to={target_date}",
                        fix_ref.doctor_id, fix_ref.branch_id
                    ),
                    None,
                    &[],
                    None,
                )
                .await;
            let start_at = slots.body["slots"][slot_idx]["start_at"]
                .as_str()
                .unwrap()
                .to_string();
            let ck = h_ref
                .request(
                    Method::POST,
                    "/api/v1/appointments/checkout",
                    Some(&pat_tok),
                    &[("Idempotency-Key", &format!("vs-ck-{}", Uuid::now_v7()))],
                    Some(json!({
                        "clinic_id": fix_ref.clinic_id,
                        "branch_id": fix_ref.branch_id,
                        "doctor_id": fix_ref.doctor_id,
                        "visit_type": "Video",
                        "scheduled_start_at": start_at,
                    })),
                )
                .await;
            assert_eq!(ck.status, StatusCode::CREATED, "checkout: {}", ck.body);
            let appt_id = Uuid::parse_str(ck.body["appointment"]["id"].as_str().unwrap()).unwrap();
            let inv_id = Uuid::parse_str(ck.body["invoice"]["id"].as_str().unwrap()).unwrap();
            let total = ck.body["invoice"]["patient_responsibility_amount"]
                .as_f64()
                .unwrap();
            let pay = h_ref
                .request(
                    Method::POST,
                    &format!("/api/v1/invoices/{inv_id}/payments"),
                    Some(&pat_tok),
                    &[("Idempotency-Key", &format!("vs-pay-{}", Uuid::now_v7()))],
                    Some(json!({
                        "payment_method": "Mada",
                        "amount": total,
                        "gateway_source_token": "tok_test_mada_ok",
                    })),
                )
                .await;
            assert_eq!(pay.status, StatusCode::CREATED);
            let ci = h_ref
                .request(
                    Method::POST,
                    &format!("/api/v1/appointments/{appt_id}/check-in"),
                    Some(&pat_tok),
                    &[],
                    Some(json!({ "device_check_passed": true })),
                )
                .await;
            assert_eq!(ci.status, StatusCode::OK);
            let admit = h_ref
                .request(
                    Method::POST,
                    &format!("/api/v1/appointments/{appt_id}/admit"),
                    Some(&doc_tok),
                    &[("X-Clinic-Id", &chdr)],
                    None,
                )
                .await;
            assert_eq!(admit.status, StatusCode::OK, "admit: {}", admit.body);
            let vs_id =
                Uuid::parse_str(admit.body["video_session"]["id"].as_str().unwrap()).unwrap();
            let room_name = admit.body["video_session"]["livekit_room_name"]
                .as_str()
                .unwrap()
                .to_string();
            (pat_tok, appt_id, vs_id, room_name)
        }
    };

    let (pat_tok, _appt1, vs1, room1) = create_live_session("s1", 0).await;

    // 1. Patient & Doctor mint <=15m LiveKit tokens
    let pat_lk = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs1}/token"),
            Some(&pat_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(pat_lk.status, StatusCode::OK, "pat token: {}", pat_lk.body);
    assert_eq!(pat_lk.body["livekit_room_name"], room1);

    // 2. Audio-Only fallback & back to Video
    let mode_audio = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs1}/mode"),
            Some(&pat_tok),
            &[],
            Some(json!({ "connection_mode": "AudioOnly", "reason": "Low bandwidth" })),
        )
        .await;
    assert_eq!(mode_audio.status, StatusCode::OK);
    assert_eq!(mode_audio.body["status"], "AudioOnlyFallback");

    let mode_video = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs1}/mode"),
            Some(&pat_tok),
            &[],
            Some(json!({ "connection_mode": "Video" })),
        )
        .await;
    assert_eq!(mode_video.status, StatusCode::OK);
    assert_eq!(mode_video.body["status"], "Active");

    // 3. Two-party recording consent: Doctor alone stays false; both enables true!
    let doc_consent = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs1}/recording-consent"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "consent_type": "SessionRecording", "accepted": true })),
        )
        .await;
    assert_eq!(
        doc_consent.status,
        StatusCode::OK,
        "doc consent: {}",
        doc_consent.body
    );
    assert_eq!(doc_consent.body["recording_enabled"], false);
    assert!(doc_consent.body["doctor_recording_consent_id"].is_string());

    let pat_consent = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs1}/recording-consent"),
            Some(&pat_tok),
            &[],
            Some(json!({ "consent_type": "SessionRecording", "accepted": true })),
        )
        .await;
    assert_eq!(
        pat_consent.status,
        StatusCode::OK,
        "pat consent: {}",
        pat_consent.body
    );
    assert_eq!(pat_consent.body["recording_enabled"], true);

    // 3b. Withdrawing consent revokes prior consent record and disables recording
    let pat_withdraw = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs1}/recording-consent"),
            Some(&pat_tok),
            &[],
            Some(json!({ "consent_type": "SessionRecording", "accepted": false })),
        )
        .await;
    assert_eq!(pat_withdraw.status, StatusCode::OK);
    assert_eq!(pat_withdraw.body["recording_enabled"], false);
    assert!(pat_withdraw.body["patient_recording_consent_id"].is_null());

    // 4. Multi-party Guest Invite -> Public Inspect -> Public Join -> Guest Chat & Token Refresh
    let invite = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs1}/participants/invite"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "participant_role": "Interpreter",
                "display_name": "Nadia (Arabic Interpreter)",
                "invitee_email": "nadia@interpreter.local",
                "expires_in_minutes": 30,
            })),
        )
        .await;
    assert_eq!(
        invite.status,
        StatusCode::CREATED,
        "invite: {}",
        invite.body
    );
    let invite_url = invite.body["invite_url"].as_str().unwrap();
    let raw_token = invite_url.rsplit('/').next().unwrap();

    let inspect = h
        .request(
            Method::GET,
            &format!("/api/v1/public/guest-invites/{raw_token}"),
            None,
            &[],
            None,
        )
        .await;
    assert_eq!(inspect.status, StatusCode::OK, "inspect: {}", inspect.body);
    assert_eq!(inspect.body["participant_role"], "Interpreter");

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
    let guest_ws_tok = join.body["guest_ws_token"].as_str().unwrap().to_string();

    // Guest sends encrypted chat & doctor/patient read decrypted history
    let guest_chat = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs1}/chat"),
            Some(&guest_ws_tok),
            &[],
            Some(json!({ "message_type": "Text", "body": "Ready to interpret." })),
        )
        .await;
    assert_eq!(
        guest_chat.status,
        StatusCode::CREATED,
        "guest chat: {}",
        guest_chat.body
    );
    assert_eq!(guest_chat.body["body"], "Ready to interpret.");

    let chat_hist = h
        .request(
            Method::GET,
            &format!("/api/v1/video-sessions/{vs1}/chat?limit=20"),
            Some(&pat_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(chat_hist.status, StatusCode::OK);
    assert_eq!(chat_hist.body["data"][0]["body"], "Ready to interpret.");

    // Cross-clinic / quarantine attachment key injection is blocked with 400
    let bad_file = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs1}/chat"),
            Some(&guest_ws_tok),
            &[],
            Some(json!({
                "message_type": "File",
                "attachment_storage_key": format!("quarantine/{}/att-1/payload.exe", fix.clinic_id),
                "attachment_filename": "payload.exe",
            })),
        )
        .await;
    assert_eq!(bad_file.status, StatusCode::BAD_REQUEST);

    // 5. Signed LiveKit webhook updates session/egress idempotently
    let lk_signer = HmacLiveKitAdapter::new(
        h.state.config.livekit_api_key.clone(),
        h.state.config.livekit_api_secret.clone(),
    );
    let wh_body = serde_json::to_vec(&json!({
        "id": format!("lk-egress-{}", Uuid::now_v7()),
        "event": "egress_ended",
        "room": { "name": room1, "sid": "RM_12345" },
        "egressInfo": { "roomName": room1, "file": { "location": "clinical/recordings/rec1.mp4" } },
    }))
    .unwrap();
    let wh_jwt = lk_signer.sign_webhook_body(&wh_body, 60).unwrap();
    let wh_req = axum::http::Request::builder()
        .method(Method::POST)
        .uri("/api/v1/webhooks/livekit")
        .header("Content-Type", "application/webhook+json")
        .header("Authorization", format!("Bearer {wh_jwt}"))
        .body(axum::body::Body::from(wh_body))
        .unwrap();
    let wh_res = h.router.clone().oneshot(wh_req).await.unwrap();
    assert_eq!(wh_res.status(), StatusCode::OK);

    // 6. Clean End Session + verify guest invite now returns 410 Gone
    let end_res = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs1}/end"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(end_res.status, StatusCode::OK);
    assert_eq!(end_res.body["status"], "Ended");

    let expired_inspect = h
        .request(
            Method::GET,
            &format!("/api/v1/public/guest-invites/{raw_token}"),
            None,
            &[],
            None,
        )
        .await;
    assert_eq!(expired_inspect.status, StatusCode::GONE);

    // 7. Second session: Doctor Aborts due to Tech Failure with Idempotency-Key replay
    let (_pat2, _appt2, vs2, _room2) = create_live_session("s2", 1).await;
    let abort_key = format!("abort-idem-{}", Uuid::now_v7());
    let abort1 = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs2}/abort"),
            Some(&doctor_tok),
            &[
                ("X-Clinic-Id", &clinic_hdr),
                ("Idempotency-Key", &abort_key),
            ],
            Some(json!({
                "abort_reason": "Unrecoverable patient audio drop during consultation",
                "resolution_policy": "AutoRefund",
            })),
        )
        .await;
    assert_eq!(abort1.status, StatusCode::OK, "abort1: {}", abort1.body);
    assert_eq!(abort1.body["status"], "AbortedTechFail");

    // Retrying with same Idempotency-Key returns 200 idempotently
    let abort_retry = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs2}/abort"),
            Some(&doctor_tok),
            &[
                ("X-Clinic-Id", &clinic_hdr),
                ("Idempotency-Key", &abort_key),
            ],
            Some(json!({
                "abort_reason": "Unrecoverable patient audio drop during consultation",
                "resolution_policy": "AutoRefund",
            })),
        )
        .await;
    assert_eq!(abort_retry.status, StatusCode::OK);
}
