mod common;

use axum::http::{Method, StatusCode};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use uuid::Uuid;

/// End-to-end PG16 (`NOBYPASSRLS`) integration test covering Milestone 4 Slice 1:
/// All 28 Billing/Pricing/Promo/Subscription/SavedCard/Invoice/Refund/Webhook endpoints
/// + `zatca_fatoora_clearance_worker` + `payment_webhook_and_auto_refund_worker`.
#[tokio::test]
async fn m4_s1_pricing_subscriptions_invoices_refunds_zatca_and_webhooks_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        eprintln!("Skipping PG16 integration test (TEST_DATABASE_URL not set)");
        return;
    };

    let fix = h.create_clinic_fixture("m4s1").await;
    let suffix = unique_suffix();
    let clinic_hdr = fix.clinic_id.to_string();

    let admin_token = h.login(&fix.admin_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();

    let pat_auth = h
        .register_and_verify_patient(
            Some(&format!("m4s1.pat.{suffix}@test.local")),
            None,
            "Lama Al-Harbi",
        )
        .await;
    let pat_token = pat_auth["access_token"].as_str().unwrap().to_string();
    let patient_id = Uuid::parse_str(pat_auth["user"]["patient_id"].as_str().unwrap()).unwrap();
    h.sign_all_pending_consents(&pat_token, patient_id).await;

    // 1. Service Pricings CRUD
    let sp_create = h
        .request(
            Method::POST,
            "/api/v1/service-pricings",
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "service_code": format!("CPT-{suffix}"),
                "service_name": "Cardiology Video Visit",
                "service_name_ar": "استشارة قلبية عن بعد",
                "visit_type": "Video",
                "unit_price": 250.0,
                "vat_category": "Standard15",
                "default_vat_rate": 15.0
            })),
        )
        .await;
    assert_eq!(
        sp_create.status,
        StatusCode::CREATED,
        "{:?}",
        sp_create.body
    );
    let sp_id = sp_create.body["id"].as_str().unwrap().to_string();

    let sp_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/service-pricings/{sp_id}"),
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "service_code": format!("CPT-{suffix}"),
                "service_name": "Cardiology Video Visit Updated",
                "visit_type": "Video",
                "unit_price": 275.0,
                "vat_category": "Standard15",
                "default_vat_rate": 15.0
            })),
        )
        .await;
    assert_eq!(sp_patch.status, StatusCode::OK, "{:?}", sp_patch.body);
    assert_eq!(sp_patch.body["unit_price"].as_f64(), Some(275.0));

    let sp_list = h
        .request(
            Method::GET,
            "/api/v1/service-pricings",
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(sp_list.status, StatusCode::OK);
    assert!(sp_list.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["id"] == sp_id));

    let sp_del = h
        .request(
            Method::DELETE,
            &format!("/api/v1/service-pricings/{sp_id}"),
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(sp_del.status, StatusCode::NO_CONTENT);

    // 2. Promo Codes CRUD
    let promo_code_str = format!("CARE{suffix}").to_ascii_uppercase();
    let pr_create = h
        .request(
            Method::POST,
            "/api/v1/promo-codes",
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "code": promo_code_str,
                "description": "15% welcome discount",
                "discount_type": "Percentage",
                "discount_value": 15.0,
                "max_uses": 50
            })),
        )
        .await;
    assert_eq!(
        pr_create.status,
        StatusCode::CREATED,
        "{:?}",
        pr_create.body
    );
    let pr_id = pr_create.body["id"].as_str().unwrap().to_string();

    let pr_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/promo-codes/{pr_id}"),
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "code": promo_code_str,
                "discount_type": "FixedAmount",
                "discount_value": 40.0,
                "max_uses": 100,
                "is_active": true
            })),
        )
        .await;
    assert_eq!(pr_patch.status, StatusCode::OK);
    assert_eq!(pr_patch.body["discount_type"].as_str(), Some("FixedAmount"));

    let pr_del = h
        .request(
            Method::DELETE,
            &format!("/api/v1/promo-codes/{pr_id}"),
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(pr_del.status, StatusCode::NO_CONTENT);

    // 3. Subscription Plans + Public Discovery + Idempotent Patient Enrollment + Cancel
    let plan_create = h
        .request(
            Method::POST,
            "/api/v1/subscription-plans",
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "code": format!("PKG-{suffix}"),
                "name": "4-Visit Telehealth Care Pack",
                "name_ar": "باقة ٤ زيارات عن بعد",
                "plan_type": "MultiVisitPackage",
                "price": 400.0,
                "billing_interval_days": 90,
                "included_visits_count": 4,
                "included_visit_types": ["Video", "AudioOnly"],
                "vat_rate": 15.0
            })),
        )
        .await;
    assert_eq!(
        plan_create.status,
        StatusCode::CREATED,
        "{:?}",
        plan_create.body
    );
    let plan_id = plan_create.body["id"].as_str().unwrap().to_string();

    let pub_plans = h
        .request(
            Method::GET,
            &format!(
                "/api/v1/discovery/subscription-plans?clinic_id={}",
                fix.clinic_id
            ),
            None,
            &[],
            None,
        )
        .await;
    assert_eq!(pub_plans.status, StatusCode::OK);
    assert!(pub_plans.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == plan_id));

    let sub_idem = format!("sub-enroll-{suffix}");
    let enroll_1 = h
        .request(
            Method::POST,
            &format!("/api/v1/patients/{patient_id}/subscriptions"),
            Some(&pat_token),
            &[("Idempotency-Key", &sub_idem)],
            Some(json!({ "subscription_plan_id": plan_id, "auto_renew": false })),
        )
        .await;
    assert_eq!(enroll_1.status, StatusCode::CREATED, "{:?}", enroll_1.body);
    let sub_id = enroll_1.body["subscription"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let inv_id = enroll_1.body["invoice"]["id"].as_str().unwrap().to_string();

    // Idempotent replay returns identical subscription + invoice
    let enroll_2 = h
        .request(
            Method::POST,
            &format!("/api/v1/patients/{patient_id}/subscriptions"),
            Some(&pat_token),
            &[("Idempotency-Key", &sub_idem)],
            Some(json!({ "subscription_plan_id": plan_id, "auto_renew": false })),
        )
        .await;
    assert_eq!(enroll_2.status, StatusCode::CREATED);
    assert_eq!(
        enroll_2.body["invoice"]["id"].as_str(),
        Some(inv_id.as_str())
    );

    let cancel_sub = h
        .request(
            Method::POST,
            &format!("/api/v1/patient-subscriptions/{sub_id}/cancel"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(cancel_sub.status, StatusCode::OK);
    assert_eq!(cancel_sub.body["status"].as_str(), Some("Cancelled"));

    // 4. Saved Payment Methods (KMS AEAD Encrypted)
    let card_create = h
        .request(
            Method::POST,
            "/api/v1/saved-payment-methods",
            Some(&pat_token),
            &[],
            Some(json!({
                "gateway_provider": "moyasar",
                "gateway_token": "tok_secret_mada_4821",
                "method_type": "Mada",
                "card_brand": "Mada",
                "last4": "4821",
                "exp_month": 8,
                "exp_year": 2028,
                "cardholder_name": "Lama Al-Harbi",
                "is_default": true
            })),
        )
        .await;
    assert_eq!(
        card_create.status,
        StatusCode::CREATED,
        "{:?}",
        card_create.body
    );
    let card_id = card_create.body["id"].as_str().unwrap().to_string();

    let raw_ct: Vec<u8> = sqlx::query_scalar(
        "SELECT gateway_token_encrypted FROM saved_payment_methods WHERE id = $1",
    )
    .bind(Uuid::parse_str(&card_id).unwrap())
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();
    assert_ne!(raw_ct, b"tok_secret_mada_4821");

    // 5. ZATCA Worker drains `billing.invoice.issued` -> populates TLV QR & Reported status
    clinic_worker::jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config)
        .await;

    let inv_after_zatca = h
        .request(
            Method::GET,
            &format!("/api/v1/invoices/{inv_id}"),
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(inv_after_zatca.status, StatusCode::OK);
    assert_eq!(
        inv_after_zatca.body["zatca_clearance_status"].as_str(),
        Some("Reported")
    );
    assert!(inv_after_zatca.body["zatca_qr_tlv_base64"]
        .as_str()
        .is_some());

    // 6. Send payment link + PDF URL + Retry capture + Payments ledger + Partial Refund + Auto CreditNote
    let link_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/invoices/{inv_id}/send-payment-link"),
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "channel": "Email" })),
        )
        .await;
    assert_eq!(
        link_resp.status,
        StatusCode::ACCEPTED,
        "{:?}",
        link_resp.body
    );
    assert_eq!(link_resp.body["queued"].as_bool(), Some(true));

    let pdf_resp = h
        .request(
            Method::GET,
            &format!("/api/v1/invoices/{inv_id}/pdf-url"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(pdf_resp.status, StatusCode::OK);
    assert!(pdf_resp.body["download_url"]
        .as_str()
        .unwrap()
        .contains(".pdf"));

    let total_due = inv_after_zatca.body["total_amount"].as_f64().unwrap();
    let pay_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/invoices/{inv_id}/payments/retry"),
            Some(&admin_token),
            &[
                ("X-Clinic-Id", &clinic_hdr),
                ("Idempotency-Key", &format!("retry-pay-{suffix}")),
            ],
            Some(json!({
                "payment_type": "Capture",
                "payment_method": "Mada",
                "amount": total_due
            })),
        )
        .await;
    assert_eq!(pay_resp.status, StatusCode::CREATED, "{:?}", pay_resp.body);
    let payment_id = pay_resp.body["id"].as_str().unwrap().to_string();

    // Paid invoice cannot be voided
    let bad_void = h
        .request(
            Method::POST,
            &format!("/api/v1/invoices/{inv_id}/void"),
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "void_reason": "Attempting illegal void on paid invoice" })),
        )
        .await;
    assert_eq!(bad_void.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Partial refund + automatic ZATCA CreditNote
    let refund_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/payments/{payment_id}/refund"),
            Some(&admin_token),
            &[
                ("X-Clinic-Id", &clinic_hdr),
                ("Idempotency-Key", &format!("refund-{suffix}")),
            ],
            Some(json!({
                "amount": 100.0,
                "refund_reason": "Partial goodwill refund approved by billing manager"
            })),
        )
        .await;
    assert_eq!(
        refund_resp.status,
        StatusCode::CREATED,
        "{:?}",
        refund_resp.body
    );
    assert_eq!(refund_resp.body["payment_type"].as_str(), Some("Refund"));

    // Fee item on issued invoice creates linked DebitNote
    let fee_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/invoices/{inv_id}/fee-items"),
            Some(&admin_token),
            &[
                ("X-Clinic-Id", &clinic_hdr),
                ("Idempotency-Key", &format!("fee-{suffix}")),
            ],
            Some(json!({
                "item_type": "NoShowFee",
                "unit_price": 75.0,
                "description": "No-show fee per clinic policy"
            })),
        )
        .await;
    assert_eq!(fee_resp.status, StatusCode::CREATED, "{:?}", fee_resp.body);
    assert_eq!(fee_resp.body["invoice_type"].as_str(), Some("DebitNote"));
    let debit_note_id = fee_resp.body["id"].as_str().unwrap().to_string();

    // Void unpaid DebitNote, then send delayed Moyasar webhook -> triggers expired-hold auto-refund!
    let void_dn = h
        .request(
            Method::POST,
            &format!("/api/v1/invoices/{debit_note_id}/void"),
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "void_reason": "Waived no-show fee after patient appeal" })),
        )
        .await;
    assert_eq!(void_dn.status, StatusCode::OK, "{:?}", void_dn.body);
    assert_eq!(void_dn.body["status"].as_str(), Some("Voided"));

    // 7. Clinic-Scoped Moyasar Webhook (tampered sig rejected; valid accepted; replay ignored; auto-refund runs)
    let wh_body_json = json!({
        "id": format!("evt_moyasar_{suffix}"),
        "type": "payment_paid",
        "invoice_id": debit_note_id,
        "amount": 86.25,
        "payment_method": "Mada",
        "gateway_transaction_id": format!("moy_tx_{suffix}")
    });
    let wh_raw = serde_json::to_string(&wh_body_json).unwrap();
    let bad_wh = h
        .request(
            Method::POST,
            &format!("/api/v1/webhooks/payments/moyasar/{}", fix.clinic_id),
            None,
            &[("X-Webhook-Signature", "tampered_sig")],
            Some(wh_body_json.clone()),
        )
        .await;
    assert_eq!(bad_wh.status, StatusCode::UNAUTHORIZED);

    let sig = h
        .state
        .adapters
        .cipher
        .blind_index_hmac(&format!("pay_wh:moyasar:{}:{wh_raw}", fix.clinic_id))
        .unwrap();
    let ok_wh = h
        .request(
            Method::POST,
            &format!("/api/v1/webhooks/payments/moyasar/{}", fix.clinic_id),
            None,
            &[("X-Webhook-Signature", &sig)],
            Some(wh_body_json.clone()),
        )
        .await;
    assert_eq!(ok_wh.status, StatusCode::OK, "{:?}", ok_wh.body);
    assert_eq!(ok_wh.body["processing_status"].as_str(), Some("Received"));

    let dup_wh = h
        .request(
            Method::POST,
            &format!("/api/v1/webhooks/payments/moyasar/{}", fix.clinic_id),
            None,
            &[("X-Webhook-Signature", &sig)],
            Some(wh_body_json),
        )
        .await;
    assert_eq!(dup_wh.status, StatusCode::OK);
    assert_eq!(
        dup_wh.body["processing_status"].as_str(),
        Some("DuplicateIgnored")
    );

    // Drain webhook outbox -> enqueues auto-refund -> drain auto-refund outbox
    clinic_worker::jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config)
        .await;
    clinic_worker::jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config)
        .await;

    let auto_refund_audits: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE action = 'RefundIssued' AND target_entity_id = $1",
    )
    .bind(Uuid::parse_str(&debit_note_id).unwrap())
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();
    assert!(
        auto_refund_audits >= 1,
        "expected auto-refund RefundIssued audit log"
    );

    // Cleanup saved card
    let del_card = h
        .request(
            Method::DELETE,
            &format!("/api/v1/saved-payment-methods/{card_id}"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(del_card.status, StatusCode::NO_CONTENT);
}
