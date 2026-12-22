use super::*;
use argon2::{password_hash::SaltString, Argon2, PasswordHasher};
use axum::{
    body::{to_bytes, Body},
    http::Request as HttpRequest,
};
use serde_json::{json, Value};
use tower::ServiceExt;

const ORIGIN: &str = "http://127.0.0.1:3000";

async fn send(
    router: &Router,
    path: &str,
    body: Value,
    cookie: &str,
    origin: &str,
    status: u16,
) -> Response {
    let request = HttpRequest::builder()
        .uri(format!("/api/{path}"))
        .method(if body.is_null() { "GET" } else { "POST" })
        .header("content-type", "application/json")
        .header("x-budget", "1")
        .header("origin", origin)
        .header("cookie", cookie)
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status().as_u16(), status, "{path}");
    response
}

async fn read(router: &Router, cookie: &str) -> Value {
    let response = send(router, "budget/2026-02", Value::Null, cookie, ORIGIN, 200).await;
    serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn private_budget(db: PgPool) {
    let password = "test-only password";
    let hash = Argon2::default()
        .hash_password(
            password.as_bytes(),
            &SaltString::generate(&mut rand_core::OsRng),
        )
        .unwrap()
        .to_string();
    let router = routes(App {
        db,
        hash,
        origin: ORIGIN.into(),
        cookie: "budget_session",
        sessions: Default::default(),
    });
    let envelope = json!({"name":"Food","amount":0,"month":"2026-02"});
    send(&router, "budget/2026-02", Value::Null, "", ORIGIN, 401).await;
    send(&router, "envelopes", envelope.clone(), "", ORIGIN, 401).await;
    send(&router, "expenses", json!({}), "", ORIGIN, 401).await;
    send(
        &router,
        "login",
        json!({"password":"incorrect"}),
        "",
        ORIGIN,
        401,
    )
    .await;
    let login = send(
        &router,
        "login",
        json!({"password":password}),
        "",
        ORIGIN,
        200,
    )
    .await;
    let header = login.headers()["set-cookie"].to_str().unwrap();
    assert!(header.contains("HttpOnly") && header.contains("SameSite=Strict"));
    let cookie = header.split(';').next().unwrap();
    send(
        &router,
        "envelopes",
        envelope.clone(),
        cookie,
        "https://other.example",
        403,
    )
    .await;
    assert_eq!(read(&router, cookie).await["envelopes"], json!([]));
    send(&router, "envelopes", envelope.clone(), cookie, ORIGIN, 201).await;
    send(&router, "envelopes", envelope, cookie, ORIGIN, 409).await;
    let id = read(&router, cookie).await["envelopes"][0]["id"]
        .as_i64()
        .unwrap();
    let funding = json!({"month":"2026-02","cash":65000,"revision":0,"envelopes":[{"id":id,"spent":0,"remaining":50000}]});
    send(&router, "funding", funding.clone(), "", ORIGIN, 401).await;
    send(&router, "funding", funding.clone(), cookie, ORIGIN, 204).await;
    send(&router, "funding", funding, cookie, ORIGIN, 409).await;
    assert_eq!(read(&router, cookie).await["funds"], 65000);
    let mut purchase = json!({"id":id,"month":"2026-02","date":29,"amount":1234,"name":"Market"});
    send(&router, "expenses", purchase.clone(), cookie, ORIGIN, 400).await;
    purchase["date"] = json!(28);
    send(&router, "expenses", purchase, cookie, ORIGIN, 201).await;
    assert_eq!(read(&router, cookie).await["entries"][0]["amount"], 1234);
    let expense = json!({"posted":"2026-02-14","name":"Bakery","account":"Cash","envelope":"Food","notes":"Lunch","kind":"","cents":-420,"spending":true});
    let mut credit = expense.clone();
    credit["cents"] = json!(320);
    credit["spending"] = json!(false);
    let mut other = expense.clone();
    other["envelope"] = json!("Travel");
    let batch = json!([expense, expense, credit, other]);
    let check = send(
        &router,
        "imports/goodbudget/preview",
        batch.clone(),
        cookie,
        ORIGIN,
        200,
    )
    .await;
    let summary: Value =
        serde_json::from_slice(&to_bytes(check.into_body(), 1024).await.unwrap()).unwrap();
    assert_eq!(summary["imported"], 4);
    assert_eq!(summary["new_envelopes"], 1);
    assert_eq!(
        read(&router, cookie).await["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    for count in [4, 0] {
        let result = send(
            &router,
            "imports/goodbudget",
            batch.clone(),
            cookie,
            ORIGIN,
            200,
        )
        .await;
        let summary: Value =
            serde_json::from_slice(&to_bytes(result.into_body(), 1024).await.unwrap()).unwrap();
        assert_eq!(summary["imported"], count);
    }
    let month = read(&router, cookie).await;
    assert_eq!(month["entries"].as_array().unwrap().len(), 5);
    assert_eq!(month["envelopes"][0]["amount"], 50000);
    assert_eq!(month["envelopes"][1]["amount"], 0);
    assert!(month["entries"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["id"] == -1 && e["amount"] == -320));
    send(&router, "logout", json!({}), cookie, ORIGIN, 200).await;
    send(&router, "budget/2026-02", Value::Null, cookie, ORIGIN, 401).await;
}

#[tokio::test]
async fn local_sign_in() {
    let password = "local-test";
    let salt = SaltString::generate(&mut rand_core::OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .unwrap()
        .to_string();
    let router = routes(App {
        db: PgPool::connect_lazy("postgres://localhost/test").unwrap(),
        hash,
        origin: ORIGIN.into(),
        cookie: "budget_session",
        sessions: Default::default(),
    });
    send(&router, "imports/goodbudget", json!([]), "", ORIGIN, 401).await;
    for origin in ["http://localhost:5173", "https://other.example"] {
        send(
            &router,
            "login",
            json!({"password":password}),
            "",
            origin,
            403,
        )
        .await;
    }
    for origin in ["http://localhost:3000", ORIGIN] {
        let response = send(
            &router,
            "login",
            json!({"password":password}),
            "",
            origin,
            200,
        )
        .await;
        let cookie = response.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        let invalid = json!([{"posted":"2026-02-30","name":"Test","account":"","envelope":"Test","notes":"","kind":"","cents":-5,"spending":true}]);
        send(&router, "imports/goodbudget", invalid, cookie, origin, 400).await;
    }
}

#[test]
fn hosted_origin_stays_exact() {
    let hosted = "https://budget.example.org";
    assert!(allowed_origin(hosted, hosted));
    assert!(!allowed_origin(hosted, ORIGIN));
    assert!(!allowed_origin(hosted, "http://localhost:3000"));
}

// Optional local check. The pool is closed before requests, so nothing can be written.
#[tokio::test]
#[ignore = "requires GOODBUDGET_CSV and Node.js with TypeScript support"]
async fn validate_local_export() {
    let output=std::process::Command::new("node").args(["--input-type=module","-e",r#"
        import {readFileSync} from 'node:fs'
        import {parseGoodbudget} from './frontend/goodbudget.ts'
        process.stdout.write(JSON.stringify(parseGoodbudget(readFileSync(process.env.GOODBUDGET_CSV,'utf8'))))
    "#]).output().unwrap();
    assert!(output.status.success());
    let rows: Value = serde_json::from_slice(&output.stdout).unwrap();
    let db = PgPool::connect_lazy("postgres://localhost/test").unwrap();
    db.close().await;
    let salt = SaltString::generate(&mut rand_core::OsRng);
    let password = "local-test";
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .unwrap()
        .to_string();
    let router = routes(App {
        db,
        hash,
        origin: ORIGIN.into(),
        cookie: "budget_session",
        sessions: Default::default(),
    });
    let login = send(
        &router,
        "login",
        json!({"password":password}),
        "",
        ORIGIN,
        200,
    )
    .await;
    let cookie = login.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    for path in ["imports/goodbudget/preview", "imports/goodbudget"] {
        let response = send(&router, path, rows.clone(), cookie, ORIGIN, 500).await;
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        assert!(body.starts_with(b"Goodbudget: connection failed"));
    }
    println!(
        "All {} records passed request decoding and validation",
        rows.as_array().unwrap().len()
    );
}
