mod common;

use axum::http::{header, Method, StatusCode};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use uuid::Uuid;

/// Automated OWASP Top 10 (2021) Defensive Security Verification Suite against live PG16
/// (`NOBYPASSRLS`) + Redis 7. Verifies:
/// - A01 Broken Access Control (RBAC, cross-tenant `X-Clinic-Id` isolation, patient IDOR)
/// - A02 Cryptographic & Token Integrity (tampered JWT, zero credential/hash leakage)
/// - A03 Injection Defense (parameterized SQLi-shaped inputs cleanly rejected/escaped)
/// - A04 Insecure Design / DoS Controls (GCRA rate limit `429` + `Retry-After`)
/// - A05 Security Misconfiguration (strict HSTS/CSP/XFO/nosniff/Cache-Control & CORS)
/// - A07 Identification & Authentication Failures (invalid bearer, query-string WS token)
/// - A08 Data & Software Integrity (unsigned/tampered webhook signature rejection)
/// - A09 Logging & Safe Error Redaction (RFC 7807 `problem+json` without SQL/stack leaks)
#[tokio::test]
async fn owasp_top10_defensive_security_controls_verification() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        eprintln!("Skipping PG16 OWASP security test (TEST_DATABASE_URL not set)");
        return;
    };

    let fix_a = h.create_clinic_fixture("owasp-a").await;
    let fix_b = h.create_clinic_fixture("owasp-b").await;
    let suffix = unique_suffix();

    let admin_a = h.login(&fix_a.admin_email, TEST_PASSWORD).await;
    let admin_a_tok = admin_a["access_token"].as_str().unwrap().to_string();
    let clinic_a_hdr = fix_a.clinic_id.to_string();
    let clinic_b_hdr = fix_b.clinic_id.to_string();

    // A02: Login response must never expose secret/hash fields
    let login_str = admin_a.to_string();
    assert!(!login_str.contains("password_hash"));
    assert!(!login_str.contains("mfa_secret"));

    let pat_a = h
        .register_and_verify_patient(
            Some(&format!("owasp.pat.a.{suffix}@test.local")),
            None,
            "Patient Alpha",
        )
        .await;
    let pat_a_tok = pat_a["access_token"].as_str().unwrap().to_string();
    let pat_b = h
        .register_and_verify_patient(
            Some(&format!("owasp.pat.b.{suffix}@test.local")),
            None,
            "Patient Beta",
        )
        .await;
    let pat_b_id = pat_b["user"]["patient_id"].as_str().unwrap().to_string();

    // -------------------------------------------------------------------------
    // A01: Broken Access Control — RBAC, Cross-Tenant Spoofing & Patient IDOR
    // -------------------------------------------------------------------------
    // 1. Patient blocked from Admin KPIs & Audit Logs (403)
    let pat_admin_kpi = h
        .request(
            Method::GET,
            "/api/v1/admin/analytics/kpis?date_from=2026-01-01&date_to=2026-12-31",
            Some(&pat_a_tok),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(pat_admin_kpi.status, StatusCode::FORBIDDEN);

    let pat_audit = h
        .request(
            Method::GET,
            "/api/v1/admin/audit-logs?limit=10",
            Some(&pat_a_tok),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(pat_audit.status, StatusCode::FORBIDDEN);

    // 2. Clinic A Admin cannot spoof X-Clinic-Id for Clinic B (403)
    let cross_tenant = h
        .request(
            Method::GET,
            "/api/v1/admin/audit-logs?limit=10",
            Some(&admin_a_tok),
            &[("X-Clinic-Id", &clinic_b_hdr)],
            None,
        )
        .await;
    assert_eq!(cross_tenant.status, StatusCode::FORBIDDEN);

    // 3. Patient A cannot read Patient B's medical chart / allergies (IDOR -> 403)
    let idor = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{pat_b_id}/allergies"),
            Some(&pat_a_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(idor.status, StatusCode::FORBIDDEN);

    // -------------------------------------------------------------------------
    // A02 & A07: Cryptographic Token Integrity & Auth Hardening
    // -------------------------------------------------------------------------
    let mut parts: Vec<&str> = admin_a_tok.split('.').collect();
    assert_eq!(parts.len(), 3);
    parts[2] = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    let tampered_jwt = parts.join(".");

    let tampered_res = h
        .request(
            Method::GET,
            "/api/v1/users/me",
            Some(&tampered_jwt),
            &[],
            None,
        )
        .await;
    assert_eq!(tampered_res.status, StatusCode::UNAUTHORIZED);

    let unauth_res = h
        .request(Method::GET, "/api/v1/users/me", None, &[], None)
        .await;
    assert_eq!(unauth_res.status, StatusCode::UNAUTHORIZED);

    // WebSocket must reject tokens leaked in query parameters
    let ws_qtok = h
        .request(
            Method::GET,
            &format!("/ws/v1?token={admin_a_tok}"),
            None,
            &[],
            None,
        )
        .await;
    assert!(
        ws_qtok.status == StatusCode::BAD_REQUEST || ws_qtok.status == StatusCode::UNAUTHORIZED,
        "WS query-string token must be rejected, got {}",
        ws_qtok.status
    );

    // -------------------------------------------------------------------------
    // A03: Injection Defense (SQLi-shaped payloads safely bound or validated)
    // -------------------------------------------------------------------------
    let sqli_login = h
        .request(
            Method::POST,
            "/api/v1/auth/login",
            None,
            &[("X-Forwarded-For", "198.51.100.10")],
            Some(json!({
                "identifier": "' OR '1'='1' --",
                "password": "invalid"
            })),
        )
        .await;
    assert_eq!(sqli_login.status, StatusCode::UNAUTHORIZED);

    let sqli_search = h
        .request(
            Method::GET,
            "/api/v1/discovery/doctors?q=%27%20UNION%20SELECT%20password_hash%20FROM%20users--",
            None,
            &[("X-Forwarded-For", "198.51.100.11")],
            None,
        )
        .await;
    assert_eq!(sqli_search.status, StatusCode::OK);
    assert!(!sqli_search.body.to_string().contains("password_hash"));

    let sqli_audit_action = h
        .request(
            Method::GET,
            "/api/v1/admin/audit-logs?action=AuthLogin%27%20OR%201%3D1--",
            Some(&admin_a_tok),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(sqli_audit_action.status, StatusCode::BAD_REQUEST);

    // -------------------------------------------------------------------------
    // A05: Security Headers & Strict CORS (Untrusted Origin Denied)
    // -------------------------------------------------------------------------
    let hdr_res = h
        .request(
            Method::GET,
            "/api/v1/health/live",
            None,
            &[("Origin", "https://untrusted-origin.example")],
            None,
        )
        .await;
    assert_eq!(hdr_res.status, StatusCode::OK);
    assert!(hdr_res
        .headers
        .get(header::STRICT_TRANSPORT_SECURITY)
        .is_some());
    assert_eq!(
        hdr_res
            .headers
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
    assert_eq!(
        hdr_res
            .headers
            .get(header::X_FRAME_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("DENY")
    );
    assert_eq!(
        hdr_res
            .headers
            .get(header::REFERRER_POLICY)
            .and_then(|v| v.to_str().ok()),
        Some("no-referrer")
    );
    assert_eq!(
        hdr_res
            .headers
            .get(header::CONTENT_SECURITY_POLICY)
            .and_then(|v| v.to_str().ok()),
        Some("default-src 'none'; frame-ancestors 'none'")
    );
    assert_eq!(
        hdr_res
            .headers
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-store")
    );
    assert!(hdr_res.headers.get("permissions-policy").is_some());
    assert!(hdr_res.headers.get("x-request-id").is_some());
    assert!(
        hdr_res
            .headers
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none(),
        "Untrusted CORS origin must never be echoed"
    );

    // -------------------------------------------------------------------------
    // A08: Webhook Signature Integrity (Unsigned/Tampered Webhooks Rejected)
    // -------------------------------------------------------------------------
    let clinic_id = fix_a.clinic_id;
    let fake_sig_headers = [
        ("X-Webhook-Signature", "deadbeef"),
        ("X-Pharmacy-Signature", "deadbeef"),
    ];

    for path in [
        format!("/api/v1/webhooks/payments/moyasar/{clinic_id}"),
        format!("/api/v1/webhooks/pharmacy/dispensed/{clinic_id}"),
        format!("/api/v1/webhooks/labs/alborg/{clinic_id}"),
        "/api/v1/webhooks/livekit".to_string(),
    ] {
        let wh = h
            .request(
                Method::POST,
                &path,
                None,
                &fake_sig_headers,
                Some(json!({ "event": "forged", "id": Uuid::now_v7() })),
            )
            .await;
        assert_eq!(
            wh.status,
            StatusCode::UNAUTHORIZED,
            "Tampered webhook at {path} must return 401, got {}",
            wh.status
        );
    }

    // -------------------------------------------------------------------------
    // A04: GCRA Rate Limit Enforcement (`429` + `Retry-After`)
    // -------------------------------------------------------------------------
    let mut got_429 = false;
    let burst_ip = format!("203.0.113.{}", (Uuid::now_v7().as_u128() % 200) + 10);
    for _ in 0..30 {
        let r = h
            .request(
                Method::GET,
                "/api/v1/discovery/doctors?limit=1",
                None,
                &[("X-Forwarded-For", &burst_ip)],
                None,
            )
            .await;
        if r.status == StatusCode::TOO_MANY_REQUESTS {
            assert!(r.headers.get(header::RETRY_AFTER).is_some());
            got_429 = true;
            break;
        }
    }
    assert!(
        got_429,
        "GCRA burst rate limiter must enforce 429 Too Many Requests"
    );

    // -------------------------------------------------------------------------
    // A09: Safe RFC 7807 Error Redaction (Zero Internal SQL / Stack Leakage)
    // -------------------------------------------------------------------------
    let bad_err = h
        .request(
            Method::GET,
            "/api/v1/admin/break-glass-events/00000000-0000-0000-0000-000000000000",
            Some(&admin_a_tok),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(bad_err.status, StatusCode::NOT_FOUND);
    assert_eq!(
        bad_err
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/problem+json")
    );
    let err_dump = bad_err.body.to_string().to_lowercase();
    assert!(!err_dump.contains("select "));
    assert!(!err_dump.contains("sqlx"));
    assert!(!err_dump.contains("postgres"));
}
