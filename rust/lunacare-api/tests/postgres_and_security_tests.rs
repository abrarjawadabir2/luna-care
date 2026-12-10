use axum::body::Body;
use base64::Engine as _;
use http::{Method, Request, StatusCode};
use lunacare_api::{
    config::{ConfigError, EnvConfig},
    db::{NewAuditEvent, PgStore},
    health_crypto::HealthCipher,
    routes::{build_router, AppState},
    security::{
        extract_trusted_client_ip, is_prohibited_audit_key, is_safe_url, is_safe_url_for_env,
        is_trusted_proxy_peer, purpose_separated_hash, sanitize_ai_output, sanitize_audit_metadata,
        sanitize_user_bio, validate_username, HashPurpose,
    },
};
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::PathBuf;
use tower::ServiceExt;

#[test]
fn production_startup_guard_blocks_insecure_or_unverified_startup() {
    // 1. Default development secrets rejected in production
    let mut env_map = HashMap::from([("NODE_ENV", "production".to_string())]);
    let res = EnvConfig::from_lookup(|k| env_map.get(k).cloned());
    assert_eq!(res.unwrap_err(), ConfigError::InsecureProductionSecrets);

    // 2. Strong JWT & SERVER secrets with default INTERNAL_SERVICE_KEY still rejected in production
    env_map.insert(
        "JWT_SECRET",
        "prod_strong_random_jwt_signing_key_998877665544".to_string(),
    );
    env_map.insert(
        "SERVER_SECRET",
        "prod_strong_random_hmac_purpose_key_1122334455".to_string(),
    );
    let res_weak_internal = EnvConfig::from_lookup(|k| env_map.get(k).cloned());
    assert_eq!(
        res_weak_internal.unwrap_err(),
        ConfigError::InsecureProductionSecrets
    );

    // 3. Strong secrets without DATABASE_URL rejected in production
    env_map.insert(
        "INTERNAL_SERVICE_KEY",
        "prod_strong_internal_service_key_77665544".to_string(),
    );
    let res2 = EnvConfig::from_lookup(|k| env_map.get(k).cloned());
    assert_eq!(res2.unwrap_err(), ConfigError::MissingProductionDatabase);

    // 4. Strong secrets + DATABASE_URL still blocked unless PRODUCTION_STORAGE_VERIFIED=true
    env_map.insert(
        "DATABASE_URL",
        "postgres://user:pass@127.0.0.1:5432/lunacare".to_string(),
    );
    let res3 = EnvConfig::from_lookup(|k| env_map.get(k).cloned());
    assert_eq!(res3.unwrap_err(), ConfigError::MissingHealthEncryptionKey);
    env_map.insert("HEALTH_ENCRYPTION_KEY", base64::engine::general_purpose::STANDARD.encode([7u8; 32]));
    let res3 = EnvConfig::from_lookup(|k| env_map.get(k).cloned());
    assert_eq!(
        res3.unwrap_err(),
        ConfigError::UnverifiedProductionReadiness
    );

    // 5. Explicitly verified production config succeeds
    env_map.insert("PRODUCTION_STORAGE_VERIFIED", "true".to_string());
    let config = EnvConfig::from_lookup(|k| env_map.get(k).cloned()).unwrap();
    let debug = format!("{config:?}");
    assert!(!debug.contains(&config.jwt_secret));
    assert!(!debug.contains(config.health_encryption_key.as_ref().unwrap()));
}

#[test]
fn cloudflare_cidr_and_security_sanitizers_match_backend_rules() {
    // 103.21.244.10 is inside 103.21.244.0/22 -> trust CF-Connecting-IP
    let cf_peer: IpAddr = "103.21.244.10".parse().unwrap();
    assert_eq!(
        extract_trusted_client_ip(Some(cf_peer), Some("198.51.100.7"), true),
        "198.51.100.7"
    );

    // Disabling Cloudflare header trust disables it even for loopback peers
    let loopback: IpAddr = "127.0.0.1".parse().unwrap();
    assert!(!is_trusted_proxy_peer(loopback, false));
    assert_eq!(
        extract_trusted_client_ip(Some(loopback), Some("198.51.100.7"), false),
        "127.0.0.1"
    );

    // 103.21.0.10 shares "103.21." prefix but is OUTSIDE /22 -> MUST NOT trust CF-Connecting-IP!
    let spoof_peer: IpAddr = "103.21.0.10".parse().unwrap();
    assert_eq!(
        extract_trusted_client_ip(Some(spoof_peer), Some("198.51.100.7"), true),
        "103.21.0.10"
    );

    // Safe URL & bio XSS checks (including userinfo authority bypass & production http://localhost block)
    assert!(!is_safe_url("javascript:alert(1)"));
    assert!(!is_safe_url("data:text/html,<script>alert(1)</script>"));
    assert!(!is_safe_url("http://localhost:80@attacker.example/x.png"));
    assert!(!is_safe_url("https://user@attacker.example/x.png"));
    assert!(is_safe_url_for_env("http://localhost:3000/a.png", true));
    assert!(!is_safe_url_for_env("http://localhost:3000/a.png", false));
    assert!(is_safe_url("https://cdn.lunacare.example/avatars/a.png"));
    assert_eq!(
        sanitize_user_bio("Hello <script>evil()</script><b>world</b> javajavascript:script:foo"),
        "Hello world foo"
    );
    let (escaped_ai, flagged) = sanitize_ai_output("<b>gentle</b>");
    assert_eq!(escaped_ai, "&lt;b&gt;gentle&lt;&#x2F;b&gt;");
    assert!(!flagged);

    // Username NFKC & reserved impersonation checks
    assert!(!validate_username("admin").valid);
    assert!(!validate_username("lunacare_support").valid);
    assert!(!validate_username("bad..name").valid);
    let ok = validate_username("@Maya_Luna");
    assert!(ok.valid);
    assert_eq!(ok.raw_username.as_deref(), Some("Maya_Luna"));
    assert_eq!(ok.normalized.as_deref(), Some("maya_luna"));

    // Recursive audit metadata sanitization
    assert!(is_prohibited_audit_key("notesEncrypted"));
    assert!(is_prohibited_audit_key("user_password"));
    assert!(is_prohibited_audit_key("latitude"));
    let dirty = json!({
        "action": "update",
        "password": "secret",
        "nested": {
            "notes_encrypted": "ciphertext",
            "safeCount": 2,
            "latitude": 23.81
        }
    });
    let clean = sanitize_audit_metadata(&dirty, 0);
    assert_eq!(
        clean,
        json!({
            "action": "update",
            "nested": { "safeCount": 2 }
        })
    );

    // Purpose-separated hashes never collide across purposes
    let h1 = purpose_separated_hash("s".repeat(32).as_str(), HashPurpose::IpRateLimit, "1.2.3.4");
    let h2 = purpose_separated_hash(
        "s".repeat(32).as_str(),
        HashPurpose::AuditReference,
        "1.2.3.4",
    );
    assert_ne!(h1, h2);
}

#[tokio::test]
async fn postgres_storage_isolation_reservations_audit_immutability_and_cascade_delete() {
    let Some(base_url) = std::env::var("TEST_DATABASE_ADMIN_URL").ok() else {
        // When invoked without live PostgreSQL env, fail only if REQUIRE_POSTGRES_TESTS=1
        if std::env::var("REQUIRE_POSTGRES_TESTS").ok().as_deref() == Some("1") {
            panic!("TEST_DATABASE_ADMIN_URL must be set when REQUIRE_POSTGRES_TESTS=1");
        }
        return;
    };

    let db_name = format!("lunacare_rs_{}", uuid::Uuid::new_v4().simple());
    let admin_pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&base_url)
        .await
        .expect("connect admin postgres");

    sqlx::query(&format!("CREATE DATABASE {db_name}"))
        .execute(&admin_pool)
        .await
        .expect("create isolated test db");

    let test_db_url = format!(
        "{}/{}",
        base_url.trim_end_matches("/postgres").trim_end_matches('/'),
        db_name
    );
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&test_db_url)
        .await
        .expect("connect test db");

    let owner_store = PgStore::new(pool.clone());
    let migrations_dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../database/migrations");
    owner_store
        .apply_migrations_from_dir(&migrations_dir)
        .await
        .expect("apply migrations cleanly");

    // Verify append-only audit triggers reject BOTH DELETE and TRUNCATE at the PostgreSQL level
    owner_store
        .record_audit(NewAuditEvent {
            event_type: "test.boot".to_string(),
            user_id: None,
            request_id: Some("req-1".to_string()),
            resource_type: "system".to_string(),
            resource_id: None,
            result: "success",
            reason_code: None,
            metadata: json!({ "notesEncrypted": "MUST_BE_STRIPPED", "ok": true }),
        })
        .await
        .unwrap();

    let delete_audit_attempt = sqlx::query("DELETE FROM public.audit_logs")
        .execute(&pool)
        .await;
    assert!(
        delete_audit_attempt.is_err(),
        "PostgreSQL append-only trigger must block audit_logs deletion"
    );

    let truncate_audit_attempt = sqlx::query("TRUNCATE public.audit_logs")
        .execute(&pool)
        .await;
    assert!(
        truncate_audit_attempt.is_err(),
        "PostgreSQL append-only trigger must block audit_logs truncation"
    );

    // Provision a least-privilege NOBYPASSRLS application role so PostgreSQL RLS is actively enforced!
    let app_role = format!(
        "lunacare_app_{}",
        &uuid::Uuid::new_v4().simple().to_string()[..12]
    );
    sqlx::query(&format!("CREATE ROLE {app_role} LOGIN NOBYPASSRLS"))
        .execute(&pool)
        .await
        .expect("create NOBYPASSRLS role");
    sqlx::query(&format!("GRANT USAGE ON SCHEMA public TO {app_role}"))
        .execute(&pool)
        .await
        .expect("grant schema usage");
    sqlx::query(&format!(
        "GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO {app_role}"
    ))
    .execute(&pool)
    .await
    .expect("grant table privileges");

    let app_db_url =
        test_db_url.replace("postgres://postgres@", &format!("postgres://{app_role}@"));
    let app_pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&app_db_url)
        .await
        .expect("connect as NOBYPASSRLS role");
    let store = PgStore::with_health_cipher(
        app_pool.clone(),
        HealthCipher::from_base64(&base64::engine::general_purpose::STANDARD.encode([7u8; 32]))
            .unwrap(),
    );

    let (_, logs) = store.get_audit_logs(None, "ADMIN").await.unwrap();
    assert_eq!(logs[0].metadata, json!({ "ok": true }));
    // Under NOBYPASSRLS, a non-admin role receives 0 audit_logs rows directly from Postgres RLS!
    let (_, user_logs) = store.get_audit_logs(None, "USER").await.unwrap();
    assert!(user_logs.is_empty());

    // Build full Axum router on top of the NOBYPASSRLS pool and exercise User A vs User B isolation & 30-day username hold
    let mut cfg = EnvConfig::from_lookup(|k| match k {
        "NODE_ENV" => Some("test".to_string()),
        _ => None,
    })
    .unwrap();
    cfg.database_url = Some(app_db_url);
    let app = build_router(AppState::new(cfg, store.clone()));

    // Register Alice
    let reg_a = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "alice@lunacare.test",
                        "password": "Password123!",
                        "displayName": "Alice",
                        "username": "alice_care"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_a.status(), StatusCode::CREATED);
    let body_a: Value = serde_json::from_slice(
        &axum::body::to_bytes(reg_a.into_body(), 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    let token_a = body_a["token"].as_str().unwrap().to_string();

    // Register Bob
    let reg_b = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "bob@lunacare.test",
                        "password": "Password123!",
                        "displayName": "Bob"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_b.status(), StatusCode::CREATED);
    let body_b: Value = serde_json::from_slice(
        &axum::body::to_bytes(reg_b.into_body(), 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    let token_b = body_b["token"].as_str().unwrap().to_string();

    // Alice logs a period; Bob attempts to DELETE Alice's period -> MUST get 403 FORBIDDEN!
    let create_p = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/periods")
                .header("authorization", format!("Bearer {token_a}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "startDate": "2026-11-01",
                        "endDate": "2026-11-05",
                        "flowLevel": "Medium",
                        "symptoms": ["Cramps"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_p.status(), StatusCode::CREATED);
    let period_json: Value = serde_json::from_slice(
        &axum::body::to_bytes(create_p.into_body(), 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    let period_id = period_json["id"].as_str().unwrap();

    let bob_steal = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/periods/{period_id}"))
                .header("authorization", format!("Bearer {token_b}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bob_steal.status(), StatusCode::FORBIDDEN);

    // Alice changes username -> old username "alice_care" is reserved for 30 days, blocking Bob!
    let change_u = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/v1/users/me")
                .header("authorization", format!("Bearer {token_a}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "username": "alice_new" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(change_u.status(), StatusCode::OK);

    let bob_snipe = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/v1/users/me")
                .header("authorization", format!("Bearer {token_b}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "username": "alice_care" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bob_snipe.status(), StatusCode::CONFLICT);

    // Promote Bob to ADMIN via trusted server helper and verify GET /api/v1/audit/logs returns 200 with sanitized entries
    let bob_id: uuid::Uuid = body_b["user"]["id"].as_str().unwrap().parse().unwrap();
    store
        .set_user_role_and_premium_for_test(bob_id, "ADMIN", true)
        .await
        .unwrap();
    let admin_audit = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/audit/logs")
                .header("authorization", format!("Bearer {token_b}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_audit.status(), StatusCode::OK);
    let admin_audit_json: Value = serde_json::from_slice(
        &axum::body::to_bytes(admin_audit.into_body(), 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(admin_audit_json["total"].as_u64().unwrap() >= 1);

    // Alice deletes her account -> token immediately invalidated (401) & records wiped!
    let del_a = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/api/v1/account")
                .header("authorization", format!("Bearer {token_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_a.status(), StatusCode::OK);

    let after_del = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/me")
                .header("authorization", format!("Bearer {token_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_del.status(), StatusCode::UNAUTHORIZED);

    app_pool.close().await;
    pool.close().await;
    sqlx::query(&format!("DROP DATABASE {db_name}"))
        .execute(&admin_pool)
        .await
        .expect("drop test db");
    let _ = sqlx::query(&format!("DROP ROLE IF EXISTS {app_role}"))
        .execute(&admin_pool)
        .await;
    admin_pool.close().await;
}
