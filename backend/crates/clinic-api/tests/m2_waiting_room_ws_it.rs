mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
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

fn mint_test_jwt(
    state: &AppState,
    user_id: Uuid,
    role: ActorRole,
    clinic_id: Uuid,
    doctor_id: Option<Uuid>,
) -> String {
    let now = Utc::now().timestamp();
    let claims = AccessTokenClaims {
        sub: user_id,
        sid: Uuid::now_v7(),
        jti: Uuid::now_v7(),
        role,
        clinic_ids: vec![clinic_id],
        patient_id: (role == ActorRole::Patient).then(Uuid::now_v7),
        doctor_id,
        is_platform_admin: false,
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

#[tokio::test]
async fn ws_gateway_enforces_subprotocol_auth_refresh_rebac_live_delivery_and_replay() {
    let (ws_url, state) = spawn_in_memory_ws_server().await;
    let clinic_id = Uuid::now_v7();
    let doctor_user_id = Uuid::now_v7();
    let doctor_id = Uuid::now_v7();
    let other_doctor_id = Uuid::now_v7();
    let token1 = mint_test_jwt(
        &state,
        doctor_user_id,
        ActorRole::Doctor,
        clinic_id,
        Some(doctor_id),
    );
    let token2 = mint_test_jwt(
        &state,
        doctor_user_id,
        ActorRole::Doctor,
        clinic_id,
        Some(doctor_id),
    );

    // 1. Query-string token MUST be rejected with 400 Bad Request (zero token in URL logs)
    let forbidden_res = tokio_tungstenite::connect_async(format!("{ws_url}?token={token1}")).await;
    assert!(
        forbidden_res.is_err(),
        "query-string token must be rejected"
    );

    // 2. Connect via Sec-WebSocket-Protocol: agy.v1, bearer.<jwt>
    let mut req = ws_url.clone().into_client_request().expect("ws req");
    req.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        format!("agy.v1, bearer.{token1}").parse().unwrap(),
    );
    let (mut ws, resp) = tokio_tungstenite::connect_async(req)
        .await
        .expect("ws connect");
    assert_eq!(
        resp.headers()
            .get("sec-websocket-protocol")
            .and_then(|v| v.to_str().ok()),
        Some("agy.v1")
    );

    let auth_frame = recv_json(&mut ws).await;
    assert_eq!(auth_frame["event_type"], "auth.authenticated");
    assert_eq!(auth_frame["role"], "Doctor");
    assert_eq!(auth_frame["heartbeat_interval_seconds"], 25);

    // 3. Heartbeat ping -> pong
    ws.send(Message::Text(
        json!({ "event_type": "heartbeat.ping", "client_ts": Utc::now().to_rfc3339() }).to_string(),
    ))
    .await
    .unwrap();
    let pong = recv_json(&mut ws).await;
    assert_eq!(pong["event_type"], "heartbeat.pong");

    // 4. ReBAC violation: subscribing to another doctor's queue returns REBAC_FORBIDDEN
    let other_ch = WsChannel::DoctorQueue {
        doctor_id: other_doctor_id,
    }
    .address();
    ws.send(Message::Text(
        json!({ "event_type": "channel.subscribe", "channel": other_ch }).to_string(),
    ))
    .await
    .unwrap();
    let err_frame = recv_json(&mut ws).await;
    assert_eq!(err_frame["event_type"], "ws.error");
    assert_eq!(err_frame["code"], "REBAC_FORBIDDEN");

    // 5. Subscribe to own doctor queue & verify live fan-out
    let my_ch = WsChannel::DoctorQueue { doctor_id };
    let my_ch_addr = my_ch.address();
    ws.send(Message::Text(
        json!({ "event_type": "channel.subscribe", "channel": my_ch_addr }).to_string(),
    ))
    .await
    .unwrap();
    let sub_ack = recv_json(&mut ws).await;
    assert_eq!(sub_ack["event_type"], "channel.subscribed");
    assert_eq!(sub_ack["replayed_count"], 0);

    let ev1 = WsEventEnvelope::new(
        my_ch,
        event_types::DOCTOR_QUEUE_PATIENT_CHECKED_IN,
        None,
        json!({ "appointment_id": Uuid::now_v7() }),
    );
    state.realtime.publish(ev1.clone()).await;
    let live1 = recv_json(&mut ws).await;
    assert_eq!(live1["event_id"], ev1.event_id.to_string());
    assert_eq!(live1["event_type"], "doctor_queue.patient_checked_in");

    // 6. Mid-call auth.refresh rotates JWT without dropping subscription
    ws.send(Message::Text(
        json!({ "event_type": "auth.refresh", "access_token": token2 }).to_string(),
    ))
    .await
    .unwrap();
    let refreshed = recv_json(&mut ws).await;
    assert_eq!(refreshed["event_type"], "auth.refreshed");

    // Close first socket, publish 2 events while offline, then reconnect with last_event_id!
    let _ = ws.close(None).await;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let ev2 = WsEventEnvelope::new(
        my_ch,
        event_types::DOCTOR_QUEUE_REORDERED,
        None,
        json!({"ordered_appointment_ids": []}),
    );
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    let ev3 = WsEventEnvelope::new(
        my_ch,
        event_types::DOCTOR_QUEUE_REORDERED,
        None,
        json!({"ordered_appointment_ids": []}),
    );
    state.realtime.publish(ev2.clone()).await;
    state.realtime.publish(ev3.clone()).await;

    // 7. Reconnect via first-frame auth.authenticate + last_event_id replay
    let (mut ws2, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("ws2 connect");
    ws2.send(Message::Text(
        json!({ "event_type": "auth.authenticate", "access_token": token2 }).to_string(),
    ))
    .await
    .unwrap();
    let auth2 = recv_json(&mut ws2).await;
    assert_eq!(auth2["event_type"], "auth.authenticated");

    ws2.send(Message::Text(
        json!({
            "event_type": "channel.subscribe",
            "channel": my_ch_addr,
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

#[tokio::test]
async fn waiting_room_nurse_readiness_admission_and_leave_queue_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };
    let fix = h.create_clinic_fixture("wr-e2e").await;
    let doctor_tok = h.login(&fix.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let target_date = (Utc::now() + Duration::days(3)).date_naive();
    h.seed_daily_template(&fix, target_date).await;

    // Seed Nurse in same clinic/branch
    let suffix = unique_suffix();
    let nurse_email = format!("nurse.wr.{suffix}@test.local");
    let pw_hash = h
        .state
        .passwords
        .hash_password(TEST_PASSWORD)
        .await
        .unwrap();
    let nurse_uid: Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, password_hash, role, full_name, account_status) VALUES ($1::citext, $2, 'Nurse'::user_role, 'WR Nurse', 'Active'::account_status) RETURNING id",
    )
    .bind(&nurse_email)
    .bind(&pw_hash)
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO staff_members (user_id, clinic_id, branch_id, staff_role, employee_code) VALUES ($1, $2, $3, 'Nurse'::staff_role, $4)",
    )
    .bind(nurse_uid)
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(format!("NR-{suffix}"))
    .execute(&h.owner_pool)
    .await
    .unwrap();
    let nurse_tok = h.login(&nurse_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();

    // Register & book 2 patients (p1 will be admitted; p2 will leave queue)
    let book_and_checkin = |tag: &'static str, slot_idx: usize| {
        let h_ref = &h;
        let fix_ref = &fix;
        async move {
            let sfx = unique_suffix();
            let auth = h_ref
                .register_and_verify_patient(
                    Some(&format!("pat.wr.{tag}.{sfx}@test.local")),
                    None,
                    &format!("Patient {tag}"),
                )
                .await;
            let tok = auth["access_token"].as_str().unwrap().to_string();
            let pid = Uuid::parse_str(auth["user"]["patient_id"].as_str().unwrap()).unwrap();
            h_ref.sign_all_pending_consents(&tok, pid).await;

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
                    Some(&tok),
                    &[("Idempotency-Key", &format!("wr-ck-{}", Uuid::now_v7()))],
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
                .expect("patient_responsibility_amount");
            let pay = h_ref
                .request(
                    Method::POST,
                    &format!("/api/v1/invoices/{inv_id}/payments"),
                    Some(&tok),
                    &[("Idempotency-Key", &format!("wr-pay-{}", Uuid::now_v7()))],
                    Some(json!({
                        "payment_method": "Mada",
                        "amount": total,
                        "gateway_source_token": "tok_test_mada_ok",
                    })),
                )
                .await;
            assert_eq!(pay.status, StatusCode::CREATED, "pay: {}", pay.body);
            let ci = h_ref
                .request(
                    Method::POST,
                    &format!("/api/v1/appointments/{appt_id}/check-in"),
                    Some(&tok),
                    &[],
                    Some(json!({ "device_check_passed": true })),
                )
                .await;
            assert_eq!(ci.status, StatusCode::OK, "check-in: {}", ci.body);
            let entry_id = Uuid::parse_str(ci.body["id"].as_str().unwrap()).unwrap();
            (tok, appt_id, entry_id)
        }
    };

    let (p1_tok, appt1, entry1) = book_and_checkin("p1", 0).await;
    let (p2_tok, appt2, _entry2) = book_and_checkin("p2", 1).await;
    let clinic_hdr = fix.clinic_id.to_string();

    // Patient reads own waiting room state
    let p1_state = h
        .request(
            Method::GET,
            &format!("/api/v1/appointments/{appt1}/waiting-room"),
            Some(&p1_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(p1_state.status, StatusCode::OK);
    assert_eq!(p1_state.body["status"], "Waiting");

    // Nurse lists nurse_board & transitions entry1 -> TriageInProgress -> ReadyForDoctor
    let board = h
        .request(
            Method::GET,
            "/api/v1/waiting-room?view=nurse_board",
            Some(&nurse_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(board.status, StatusCode::OK, "board: {}", board.body);
    assert_eq!(board.body["data"].as_array().unwrap().len(), 2);

    let patch_res = h
        .request(
            Method::PATCH,
            &format!("/api/v1/waiting-room/{entry1}/status"),
            Some(&nurse_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "status": "TriageInProgress" })),
        )
        .await;
    assert_eq!(
        patch_res.status,
        StatusCode::OK,
        "patch: {}",
        patch_res.body
    );
    assert_eq!(patch_res.body["status"], "TriageInProgress");

    // Terminal statuses (Admitted/NoShow/LeftQueue) must be rejected by Nurse Kanban PATCH
    let bad_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/waiting-room/{entry1}/status"),
            Some(&nurse_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "status": "NoShow" })),
        )
        .await;
    assert_eq!(bad_patch.status, StatusCode::UNPROCESSABLE_ENTITY);

    let ready_res = h
        .request(
            Method::POST,
            &format!("/api/v1/waiting-room/{entry1}/mark-ready"),
            Some(&nurse_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(
        ready_res.status,
        StatusCode::OK,
        "ready: {}",
        ready_res.body
    );
    assert_eq!(ready_res.body["status"], "ReadyForDoctor");
    assert!(ready_res.body["triage_ready_at"].is_string());

    // Doctor lists doctor_queue & atomically admits patient 1
    let doc_q = h
        .request(
            Method::GET,
            "/api/v1/waiting-room?view=doctor_queue",
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(doc_q.status, StatusCode::OK, "doc_q: {}", doc_q.body);
    assert_eq!(doc_q.body["data"][0]["entry"]["id"], entry1.to_string());

    let admit = h
        .request(
            Method::POST,
            &format!("/api/v1/appointments/{appt1}/admit"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(admit.status, StatusCode::OK, "admit: {}", admit.body);
    assert_eq!(admit.body["appointment"]["status"], "InProgress");
    assert_eq!(admit.body["encounter"]["status"], "Open");
    assert_eq!(admit.body["encounter"]["encounter_type"], "LiveVideo");
    assert!(admit.body["video_session"]["livekit_room_name"].is_string());
    assert!(admit.body["livekit"]["livekit_token"].is_string());

    // Double-admit must return 422 STATE_MACHINE_VIOLATION
    let double_admit = h
        .request(
            Method::POST,
            &format!("/api/v1/appointments/{appt1}/admit"),
            Some(&doctor_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(double_admit.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Patient 2 leaves waiting room queue -> LeftQueue & Appointment Cancelled
    let leave = h
        .request(
            Method::POST,
            &format!("/api/v1/appointments/{appt2}/waiting-room/leave"),
            Some(&p2_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(leave.status, StatusCode::OK, "leave: {}", leave.body);
    assert_eq!(leave.body["status"], "LeftQueue");
}
