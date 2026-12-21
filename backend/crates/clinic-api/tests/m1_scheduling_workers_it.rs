mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::{ClinicFixture, TestHarness};
use serde_json::json;
use uuid::Uuid;

async fn setup_booked_patient(h: &TestHarness, tag: &str) -> (String, Uuid) {
    let suffix = &Uuid::now_v7().simple().to_string()[..8];
    let auth = h
        .register_and_verify_patient(
            Some(&format!("{tag}.{suffix}@test.local")),
            None,
            &format!("Patient {tag}"),
        )
        .await;
    let token = auth["access_token"].as_str().expect("token").to_string();
    let patient_id =
        Uuid::parse_str(auth["user"]["patient_id"].as_str().expect("pid")).expect("uuid");
    h.sign_all_pending_consents(&token, patient_id).await;
    (token, patient_id)
}

async fn fetch_slots(
    h: &TestHarness,
    fix: &ClinicFixture,
    target_date: NaiveDate,
) -> Vec<serde_json::Value> {
    let url = format!(
        "/api/v1/discovery/doctors/{}/slots?branch_id={}&visit_type=Video&date_from={target_date}&date_to={target_date}",
        fix.doctor_id, fix.branch_id
    );
    let resp = h.request(Method::GET, &url, None, &[], None).await;
    assert_eq!(resp.status, StatusCode::OK, "slots fetch: {}", resp.body);
    resp.body["slots"].as_array().expect("slots array").clone()
}

#[tokio::test]
async fn concurrent_gist_double_booking_and_redis_slot_cache_invalidation() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let fix = h.create_clinic_fixture("gist").await;
    let target_date = (Utc::now() + Duration::days(3)).date_naive();
    h.seed_daily_template(&fix, target_date).await;

    let (token_a, _) = setup_booked_patient(&h, "gista").await;
    let (token_b, _) = setup_booked_patient(&h, "gistb").await;

    // 1. Fetch available slots -> populates 20s Redis cache key
    let slots = fetch_slots(&h, &fix, target_date).await;
    assert!(
        slots.len() >= 2,
        "expected at least 2 slots, got {}",
        slots.len()
    );
    let chosen_start = slots[0]["start_at"].as_str().expect("start_at").to_string();

    let cache_key = format!(
        "slots:v1:{}:{}:Video:{target_date}:{target_date}",
        fix.doctor_id, fix.branch_id
    );
    let cached_before = h.redis_get(&cache_key).await;
    assert!(
        cached_before.is_some(),
        "expected live Redis slot cache hit for {cache_key}"
    );

    // 2. Race two simultaneous checkouts for the EXACT same doctor & slot -> GiST enforces 1 win, 1 409
    let payload = json!({
        "clinic_id": fix.clinic_id,
        "branch_id": fix.branch_id,
        "department_id": fix.department_id,
        "doctor_id": fix.doctor_id,
        "visit_type": "Video",
        "scheduled_start_at": chosen_start
    });
    let idem_a = format!("it-gist-a-{}", Uuid::now_v7());
    let idem_b = format!("it-gist-b-{}", Uuid::now_v7());
    let hdrs_a = [("Idempotency-Key", idem_a.as_str())];
    let hdrs_b = [("Idempotency-Key", idem_b.as_str())];

    let (res_a, res_b) = tokio::join!(
        h.request(
            Method::POST,
            "/api/v1/appointments/checkout",
            Some(&token_a),
            &hdrs_a,
            Some(payload.clone()),
        ),
        h.request(
            Method::POST,
            "/api/v1/appointments/checkout",
            Some(&token_b),
            &hdrs_b,
            Some(payload),
        )
    );

    let (winner, loser) = if res_a.status == StatusCode::CREATED {
        (res_a, res_b)
    } else {
        (res_b, res_a)
    };
    assert_eq!(
        winner.status,
        StatusCode::CREATED,
        "winner: {}",
        winner.body
    );
    assert_eq!(loser.status, StatusCode::CONFLICT, "loser: {}", loser.body);
    assert_eq!(loser.body["code"], json!("SLOT_CONFLICT"));
    assert_eq!(loser.body["waitlist_eligible"], json!(true));
    assert!(
        loser.body["suggested_slots"]
            .as_array()
            .map(|s| !s.is_empty())
            .unwrap_or(false),
        "409 SLOT_CONFLICT must include suggested_slots: {}",
        loser.body
    );

    // 3. Booking invalidated the doctor's Redis slot cache & subsequent read excludes booked slot
    let cached_after = h.redis_get(&cache_key).await;
    assert!(
        cached_after.is_none(),
        "booking must invalidate Redis slot cache key {cache_key}"
    );
    let slots_after = fetch_slots(&h, &fix, target_date).await;
    assert!(
        !slots_after
            .iter()
            .any(|s| s["start_at"].as_str() == Some(chosen_start.as_str())),
        "booked slot must no longer appear in available slots"
    );
}

#[tokio::test]
async fn payment_capture_idempotency_hold_expired_and_expiry_sweeper() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let fix = h.create_clinic_fixture("pay").await;
    let target_date = (Utc::now() + Duration::days(4)).date_naive();
    h.seed_daily_template(&fix, target_date).await;
    let (token, _) = setup_booked_patient(&h, "payer").await;

    let slots = fetch_slots(&h, &fix, target_date).await;
    let slot_1 = slots[0]["start_at"].as_str().expect("slot_1").to_string();
    let slot_2 = slots[1]["start_at"].as_str().expect("slot_2").to_string();

    // 1. Book slot_1 & capture payment -> Scheduled + Paid, idempotent replay returns same payment
    let book_1 = h
        .request(
            Method::POST,
            "/api/v1/appointments/checkout",
            Some(&token),
            &[("Idempotency-Key", &format!("book-{}", Uuid::now_v7()))],
            Some(json!({
                "clinic_id": fix.clinic_id,
                "branch_id": fix.branch_id,
                "department_id": fix.department_id,
                "doctor_id": fix.doctor_id,
                "visit_type": "Video",
                "scheduled_start_at": slot_1
            })),
        )
        .await;
    assert_eq!(book_1.status, StatusCode::CREATED);
    let appt_1_id = book_1.body["appointment"]["id"]
        .as_str()
        .expect("appt_1_id");
    let inv_1_id = book_1.body["invoice"]["id"].as_str().expect("inv_1_id");
    let total_1 = book_1.body["invoice"]["patient_responsibility_amount"]
        .as_f64()
        .expect("amount");

    let pay_key = format!("pay-{}", Uuid::now_v7());
    let pay_body = json!({
        "payment_method": "Mada",
        "amount": total_1,
        "gateway_source_token": "tok_test_mada_ok"
    });
    let pay_1 = h
        .request(
            Method::POST,
            &format!("/api/v1/invoices/{inv_1_id}/payments"),
            Some(&token),
            &[("Idempotency-Key", pay_key.as_str())],
            Some(pay_body.clone()),
        )
        .await;
    assert_eq!(pay_1.status, StatusCode::CREATED, "pay_1: {}", pay_1.body);
    let pay_1_id = pay_1.body["id"].as_str().expect("pay_1_id");

    let pay_replay = h
        .request(
            Method::POST,
            &format!("/api/v1/invoices/{inv_1_id}/payments"),
            Some(&token),
            &[("Idempotency-Key", pay_key.as_str())],
            Some(pay_body),
        )
        .await;
    assert_eq!(pay_replay.status, StatusCode::CREATED);
    assert_eq!(pay_replay.body["id"].as_str(), Some(pay_1_id));

    let appt_after = h
        .request(
            Method::GET,
            &format!("/api/v1/appointments/{appt_1_id}"),
            Some(&token),
            &[],
            None,
        )
        .await;
    assert_eq!(appt_after.body["status"], json!("Scheduled"));

    // 2. Book slot_2, backdate payment_hold_expires_at -> 422 HOLD_EXPIRED, then sweeper cancels & voids
    let book_2 = h
        .request(
            Method::POST,
            "/api/v1/appointments/checkout",
            Some(&token),
            &[("Idempotency-Key", &format!("book2-{}", Uuid::now_v7()))],
            Some(json!({
                "clinic_id": fix.clinic_id,
                "branch_id": fix.branch_id,
                "department_id": fix.department_id,
                "doctor_id": fix.doctor_id,
                "visit_type": "Video",
                "scheduled_start_at": slot_2
            })),
        )
        .await;
    assert_eq!(book_2.status, StatusCode::CREATED);
    let appt_2_id =
        Uuid::parse_str(book_2.body["appointment"]["id"].as_str().expect("appt2")).expect("uuid");
    let inv_2_id =
        Uuid::parse_str(book_2.body["invoice"]["id"].as_str().expect("inv2")).expect("uuid");
    let total_2 = book_2.body["invoice"]["patient_responsibility_amount"]
        .as_f64()
        .expect("amount2");

    sqlx::query(
        "UPDATE appointments SET payment_hold_expires_at = now() - INTERVAL '2 minutes' WHERE id = $1",
    )
    .bind(appt_2_id)
    .execute(&h.owner_pool)
    .await
    .expect("expire hold");

    let expired_pay = h
        .request(
            Method::POST,
            &format!("/api/v1/invoices/{inv_2_id}/payments"),
            Some(&token),
            &[("Idempotency-Key", &format!("payexp-{}", Uuid::now_v7()))],
            Some(json!({ "payment_method": "Card", "amount": total_2 })),
        )
        .await;
    assert_eq!(expired_pay.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(expired_pay.body["code"], json!("HOLD_EXPIRED"));

    clinic_worker::jobs::sweep_expired_payment_holds(&h.worker_pool, h.state.cache.as_ref()).await;

    let appt_2_status: String =
        sqlx::query_scalar("SELECT status::TEXT FROM appointments WHERE id = $1")
            .bind(appt_2_id)
            .fetch_one(&h.owner_pool)
            .await
            .expect("appt2 status");
    let inv_2_status: String =
        sqlx::query_scalar("SELECT status::TEXT FROM invoices WHERE id = $1")
            .bind(inv_2_id)
            .fetch_one(&h.owner_pool)
            .await
            .expect("inv2 status");
    assert_eq!(appt_2_status, "Cancelled");
    assert_eq!(inv_2_status, "Voided");
}

#[tokio::test]
async fn cancellation_triggers_waitlist_auto_backfill_and_offer_expiry_cascade() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let fix = h.create_clinic_fixture("wl").await;
    let target_date = (Utc::now() + Duration::days(5)).date_naive();
    h.seed_daily_template(&fix, target_date).await;

    let (token_booker, _) = setup_booked_patient(&h, "wlbooker").await;
    let (token_w1, _) = setup_booked_patient(&h, "wlone").await;
    let (token_w2, _) = setup_booked_patient(&h, "wltwo").await;

    let slots = fetch_slots(&h, &fix, target_date).await;
    let slot_start = slots[0]["start_at"]
        .as_str()
        .expect("slot_start")
        .to_string();

    // 1. Booker books & pays
    let booked = h
        .request(
            Method::POST,
            "/api/v1/appointments/checkout",
            Some(&token_booker),
            &[("Idempotency-Key", &format!("wlbook-{}", Uuid::now_v7()))],
            Some(json!({
                "clinic_id": fix.clinic_id,
                "branch_id": fix.branch_id,
                "department_id": fix.department_id,
                "doctor_id": fix.doctor_id,
                "visit_type": "Video",
                "scheduled_start_at": slot_start
            })),
        )
        .await;
    assert_eq!(booked.status, StatusCode::CREATED);
    let appt_id = booked.body["appointment"]["id"].as_str().expect("appt_id");
    let inv_id = booked.body["invoice"]["id"].as_str().expect("inv_id");
    let total = booked.body["invoice"]["patient_responsibility_amount"]
        .as_f64()
        .expect("total");

    let paid = h
        .request(
            Method::POST,
            &format!("/api/v1/invoices/{inv_id}/payments"),
            Some(&token_booker),
            &[("Idempotency-Key", &format!("wlpay-{}", Uuid::now_v7()))],
            Some(json!({ "payment_method": "Card", "amount": total })),
        )
        .await;
    assert_eq!(paid.status, StatusCode::CREATED);

    // 2. Two patients join the waitlist; elevate w1 priority so ordering is deterministic
    let wl_req = json!({
        "clinic_id": fix.clinic_id,
        "branch_id": fix.branch_id,
        "doctor_id": fix.doctor_id,
        "preferred_visit_type": "Video",
        "preferred_date_from": target_date,
        "preferred_date_to": target_date
    });
    let w1 = h
        .request(
            Method::POST,
            "/api/v1/waitlist",
            Some(&token_w1),
            &[],
            Some(wl_req.clone()),
        )
        .await;
    assert_eq!(w1.status, StatusCode::CREATED);
    let w1_id = Uuid::parse_str(w1.body["id"].as_str().expect("w1_id")).expect("uuid");

    let w2 = h
        .request(
            Method::POST,
            "/api/v1/waitlist",
            Some(&token_w2),
            &[],
            Some(wl_req),
        )
        .await;
    assert_eq!(w2.status, StatusCode::CREATED);
    let w2_id = Uuid::parse_str(w2.body["id"].as_str().expect("w2_id")).expect("uuid");

    sqlx::query("UPDATE waitlist_entries SET priority = 10 WHERE id = $1")
        .bind(w1_id)
        .execute(&h.owner_pool)
        .await
        .expect("elevate w1 priority");

    // 3. Booker cancels -> enqueues scheduling.slot.released -> worker offers slot to w1
    let cancelled = h
        .request(
            Method::POST,
            &format!("/api/v1/appointments/{appt_id}/cancel"),
            Some(&token_booker),
            &[],
            Some(json!({ "cancellation_reason": "Schedule changed by patient" })),
        )
        .await;
    assert_eq!(cancelled.status, StatusCode::OK);

    h.drain_outbox_until_settled().await;

    let w1_status: String =
        sqlx::query_scalar("SELECT status::TEXT FROM waitlist_entries WHERE id = $1")
            .bind(w1_id)
            .fetch_one(&h.owner_pool)
            .await
            .expect("w1 status");
    let w2_status: String =
        sqlx::query_scalar("SELECT status::TEXT FROM waitlist_entries WHERE id = $1")
            .bind(w2_id)
            .fetch_one(&h.owner_pool)
            .await
            .expect("w2 status");
    assert_eq!(w1_status, "Notified");
    assert_eq!(w2_status, "Active");

    // 4. Expire w1's offer -> sweep_expired_waitlist_offers + drain_outbox_batch cascades to w2!
    sqlx::query(
        "UPDATE waitlist_entries SET offer_expires_at = now() - INTERVAL '1 minute' WHERE id = $1",
    )
    .bind(w1_id)
    .execute(&h.owner_pool)
    .await
    .expect("expire w1 offer");

    clinic_worker::jobs::sweep_expired_waitlist_offers(&h.worker_pool).await;
    h.drain_outbox_until_settled().await;

    let w1_after: String =
        sqlx::query_scalar("SELECT status::TEXT FROM waitlist_entries WHERE id = $1")
            .bind(w1_id)
            .fetch_one(&h.owner_pool)
            .await
            .expect("w1 after");
    let w2_after: String =
        sqlx::query_scalar("SELECT status::TEXT FROM waitlist_entries WHERE id = $1")
            .bind(w2_id)
            .fetch_one(&h.owner_pool)
            .await
            .expect("w2 after");
    assert_eq!(w1_after, "Expired");
    assert_eq!(w2_after, "Notified");
}
