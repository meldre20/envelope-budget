use super::*;
use argon2::{password_hash::SaltString, Argon2, PasswordHasher};
use axum::Json;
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
        .header("host", origin.split_once("://").unwrap().1)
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
async fn private_budget(db: SqlitePool) {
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
        allow_localhost: false,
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
    let manual = &month["entries"][0];
    assert_eq!(manual["name"], "Market");
    assert_eq!(manual["revision"], 1);
    assert!(month["entries"].as_array().unwrap()[1..]
        .iter()
        .all(|e| e["expense_id"].is_null()));
    let path = format!("expenses/{}", manual["expense_id"]);
    let mut edit = json!({"month":"2026-02","date":29,"name":"Corrected","amount":995,"id":month["envelopes"][1]["id"],"revision":1});
    send(&router, &path, edit.clone(), "", ORIGIN, 401).await;
    send(
        &router,
        &path,
        edit.clone(),
        cookie,
        "https://other.example",
        403,
    )
    .await;
    send(&router, &path, edit.clone(), cookie, ORIGIN, 400).await;
    edit["date"] = json!(20);
    send(&router, &path, edit.clone(), cookie, ORIGIN, 204).await;
    send(&router, &path, edit.clone(), cookie, ORIGIN, 409).await;
    let updated = read(&router, cookie).await;
    let row = &updated["entries"][0];
    assert_eq!(row["expense_id"], manual["expense_id"]);
    assert_eq!(row["revision"], 2);
    assert_eq!(row["amount"], 995);
    assert_eq!(row["date"], 20);
    assert_eq!(row["name"], "Corrected");
    assert_eq!(row["envelope"], "Travel");
    assert_eq!(updated["entries"].as_array().unwrap().len(), 5);
    edit["revision"] = json!(2);
    edit["month"] = json!("2026-03");
    let mut invalid = edit.clone();
    invalid["id"] = json!(-99);
    send(&router, &path, invalid, cookie, ORIGIN, 409).await;
    send(
        &router,
        "envelopes",
        json!({"name":"March","amount":0,"month":"2026-03"}),
        cookie,
        ORIGIN,
        201,
    )
    .await;
    let march = send(&router, "budget/2026-03", Value::Null, cookie, ORIGIN, 200).await;
    let march: Value =
        serde_json::from_slice(&to_bytes(march.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(march["envelopes"][0]["id"], id);
    edit["id"] = march["envelopes"][2]["id"].clone();
    send(&router, &path, edit, cookie, ORIGIN, 204).await;
    let moved = send(&router, "budget/2026-03", Value::Null, cookie, ORIGIN, 200).await;
    let moved: Value =
        serde_json::from_slice(&to_bytes(moved.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(moved["entries"][0]["expense_id"], manual["expense_id"]);
    assert_eq!(
        read(&router, cookie).await["entries"].as_array().unwrap(),
        &month["entries"].as_array().unwrap()[1..]
    );
    let imported = &month["entries"][1];
    let imported_id = imported["import_id"].as_i64().unwrap();
    let path = format!("history/{imported_id}");
    let change = json!({"month":"2026-02","date":18,"id":id,"revision":1,"name":"New name",
        "amount":875,"notes":"edited","account":"Card","envelope":""});
    send(&router, &path, change.clone(), "", ORIGIN, 401).await;
    send(&router, &path, change.clone(), cookie, ORIGIN, 204).await;
    send(&router, &path, change, cookie, ORIGIN, 409).await;
    let corrected = read(&router, cookie).await;
    assert_eq!(corrected["entries"][0]["name"], "New name");
    assert_eq!(corrected["entries"][0]["amount"], 875);
    assert_eq!(corrected["entries"][0]["revision"], 2);
    let credit_id = corrected["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == -1)
        .unwrap()["import_id"]
        .as_i64()
        .unwrap();
    let credit_change = json!({"month":"2026-02","date":25,"id":-1,"revision":1,"name":"Refund",
        "amount":-750,"notes":"returned","account":"Cash","envelope":"Food"});
    send(
        &router,
        &format!("history/{credit_id}"),
        credit_change,
        cookie,
        ORIGIN,
        204,
    )
    .await;
    let credit_month = read(&router, cookie).await;
    assert_eq!(credit_month["entries"][0]["amount"], -750);
    assert_eq!(credit_month["entries"][0]["id"], -1);
    let new_purchase = json!({"id":id,"month":"2026-02","date":26,"amount":500,"name":"Second"});
    send(&router, "expenses", new_purchase, cookie, ORIGIN, 201).await;
    let current = read(&router, cookie).await;
    let mut delete = json!({"month":"2026-02","items":[
        {"source":"manual","id":current["entries"][0]["expense_id"],"revision":1},
        {"source":"imported","id":credit_id,"revision":1}]});
    let endpoint = "transactions/delete";
    send(&router, endpoint, delete.clone(), "", ORIGIN, 401).await;
    send(
        &router,
        endpoint,
        delete.clone(),
        cookie,
        "https://other.example",
        403,
    )
    .await;
    send(&router, endpoint, delete.clone(), cookie, ORIGIN, 409).await;
    assert_eq!(read(&router, cookie).await, current);
    delete["items"][1]["revision"] = json!(2);
    send(&router, endpoint, delete.clone(), cookie, ORIGIN, 204).await;
    send(&router, endpoint, delete, cookie, ORIGIN, 409).await;
    let after = read(&router, cookie).await;
    assert_eq!(after["entries"].as_array().unwrap().len(), 3);
    assert_eq!(after["entries"][0]["amount"], 875);
    send(&router, "imports/goodbudget", batch, cookie, ORIGIN, 200).await;
    assert_eq!(read(&router, cookie).await, after);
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
        db: SqlitePool::connect_lazy("sqlite::memory:").unwrap(),
        hash,
        origin: ORIGIN.into(),
        cookie: "budget_session",
        allow_localhost: false,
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
    let db = SqlitePool::connect_lazy("sqlite::memory:").unwrap();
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
        allow_localhost: false,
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

#[sqlx::test(migrations = "./migrations")]
async fn history_does_not_reset_balances(db: SqlitePool) {
    // Two legacy months with different opening balances and the same envelope.
    sqlx::raw_sql("
        INSERT INTO monthly_funds(period,funds_cents) VALUES ('2025-12-01',80000),('2026-01-01',50000);
        INSERT INTO envelopes(id,period,name,limit_cents) VALUES
            (1,'2025-12-01','Food',40000),(2,'2026-01-01','FOOD',20000);
        INSERT INTO expenses(envelope_id,merchant,amount_cents,day) VALUES
            (1,'Before',9000,30),(2,'After',3000,10);
        INSERT INTO goodbudget_history(posted,name,account,envelope,notes,kind,cents,spending,occurrence)
            VALUES ('2026-02-03','Store','','Food','','',-1200,1,1),
            ('2026-02-03','Transfer','','Food','','',-900,0,1);
    ").execute(&db).await.unwrap();
    let app = App {
        db,
        hash: String::new(),
        origin: ORIGIN.into(),
        cookie: "budget_session",
        allow_localhost: false,
        sessions: Default::default(),
    };
    async fn snapshot(app: &App, month: &str) -> Value {
        let Json(budget) = budget::read(State(app.clone()), axum::extract::Path(month.to_string()))
            .await
            .unwrap();
        serde_json::to_value(budget).unwrap()
    }
    let jan = snapshot(&app, "2026-01").await;
    assert_eq!(jan["funds"], 50000);
    assert_eq!(
        jan["envelopes"],
        json!([{"id":1,"name":"Food","amount":20000,"spent":4200,"lifetime":13200,"assigned":true,"history":true}])
    );
    assert_eq!(jan["entries"][0]["id"], 1);
    for month in ["2025-12", "2026-02", "2026-03"] {
        let other = snapshot(&app, month).await;
        assert_eq!(other["funds"], jan["funds"]);
        assert_eq!(other["envelopes"], jan["envelopes"]);
    }
    let purchase = serde_json::from_value(
        json!({"month":"2026-03","id":1,"name":"March","amount":600,"date":2}),
    )
    .unwrap();
    budget::expense(State(app.clone()), Json(purchase))
        .await
        .unwrap();
    let after = snapshot(&app, "2025-12").await;
    assert_eq!(after["envelopes"][0]["spent"], 4800);
    assert_eq!(after["envelopes"][0]["lifetime"], 13800);
    let assignment = serde_json::from_value(
        json!({"revision":1,"cash":45200,"envelopes":[{"id":1,"remaining":10000,"spent":4800}]}),
    )
    .unwrap();
    budget::fund(State(app.clone()), Json(assignment))
        .await
        .unwrap();
    let march = snapshot(&app, "2026-03").await;
    assert_eq!(march["funds"], 50000);
    assert_eq!(march["envelopes"][0]["amount"], 14800);
    assert_eq!(march["entries"][0]["id"], 1);
    let selection=serde_json::from_value(json!({"month":"2026-03","items":[{"id":march["entries"][0]["expense_id"],"source":"manual","revision":1}]})).unwrap();
    budget::delete_transactions(State(app.clone()), Json(selection))
        .await
        .unwrap();
    let restored = snapshot(&app, "2026-01").await;
    assert_eq!(restored["envelopes"][0]["spent"], 4200);
    assert_eq!(restored["envelopes"][0]["lifetime"], 13200);
}

#[sqlx::test(migrations = "./migrations")]
async fn manage_envelopes(db: SqlitePool) {
    let salt = SaltString::generate(&mut rand_core::OsRng);
    let password = "envelope test password";
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .unwrap()
        .to_string();
    let router = routes(App {
        db: db.clone(),
        hash,
        origin: ORIGIN.into(),
        cookie: "budget_session",
        allow_localhost: false,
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
    sqlx::raw_sql(
        "
        INSERT INTO monthly_funds(period,funds_cents) VALUES ('2026-02-01',90000);
        INSERT INTO envelopes(id,period,name,limit_cents) VALUES
        (1,'2026-01-01','food',0),(2,'2026-02-01','Food',25000),
        (3,'2026-02-01','Savings',12000),(4,'2026-02-01','Empty',0),
        (5,'2026-02-01','Old',0),(6,'2026-02-01','Credit',0),
        (7,'2026-02-01','Split',0);
        INSERT INTO expenses(envelope_id,merchant,amount_cents,day,deleted) VALUES
        (1,'Jan',500,3,0),(2,'Feb',1200,5,0),(5,'Deleted',500,1,1);
    ",
    )
    .execute(&db)
    .await
    .unwrap();
    let purchase = json!({"posted":"2026-02-12","name":"Shop","account":"Cash","envelope":"Food","notes":"","kind":"","cents":-850,"spending":true});
    let mut credit = purchase.clone();
    credit["envelope"] = json!("Credit");
    credit["cents"] = json!(200);
    credit["spending"] = json!(false);
    credit["details"] = json!("Split|2.00");
    send(
        &router,
        "imports/goodbudget",
        json!([purchase, credit]),
        cookie,
        ORIGIN,
        200,
    )
    .await;
    let rename = json!({"current":"food","name":"Groceries"});
    send(
        &router,
        "envelopes/1/rename",
        rename.clone(),
        "",
        ORIGIN,
        401,
    )
    .await;
    send(
        &router,
        "envelopes/1/rename",
        rename.clone(),
        cookie,
        "https://other.example",
        403,
    )
    .await;
    for (name, status) in [("   ", 400), ("sAVings", 409)] {
        send(
            &router,
            "envelopes/1/rename",
            json!({"current":"food","name":name}),
            cookie,
            ORIGIN,
            status,
        )
        .await;
    }
    send(
        &router,
        "envelopes/1/rename",
        rename.clone(),
        cookie,
        ORIGIN,
        204,
    )
    .await;
    send(&router, "envelopes/1/rename", rename, cookie, ORIGIN, 412).await;
    let renamed = read(&router, cookie).await;
    assert_eq!(renamed["envelopes"][0]["name"], "Groceries");
    assert_eq!(renamed["envelopes"][0]["amount"], 25000);
    assert_eq!(renamed["envelopes"][0]["spent"], 2050);
    assert_eq!(renamed["envelopes"][0]["lifetime"], 2550);
    assert!(renamed["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["id"] == 1)
        .all(|e| e["envelope"] == "Groceries"));
    send(
        &router,
        "envelopes",
        json!({"month":"2026-02","name":"Food","amount":0}),
        cookie,
        ORIGIN,
        409,
    )
    .await;
    send(
        &router,
        "envelopes/1/rename",
        json!({"current":"Groceries","name":"Market"}),
        cookie,
        ORIGIN,
        204,
    )
    .await;
    let mut future = purchase.clone();
    future["posted"] = json!("2026-03-01");
    send(
        &router,
        "imports/goodbudget",
        json!([purchase, credit, future]),
        cookie,
        ORIGIN,
        200,
    )
    .await;
    let updated = read(&router, cookie).await;
    assert_eq!(updated["envelopes"].as_array().unwrap().len(), 6);
    assert_eq!(updated["envelopes"][0]["lifetime"], 3400);
    assert_eq!(updated["envelopes"][0]["spent"], 2900);
    assert_eq!(updated["entries"][0]["envelope"], "Market");
    send(
        &router,
        "envelopes/1/rename",
        json!({"current":"Market","name":"Food"}),
        cookie,
        ORIGIN,
        204,
    )
    .await;
    for (id, name, status) in [
        (1, "Food", 409),
        (3, "Savings", 422),
        (5, "Old", 409),
        (6, "Credit", 409),
        (7, "Split", 409),
        (4, "Wrong", 412),
    ] {
        send(
            &router,
            &format!("envelopes/{id}/delete"),
            json!({"current":name}),
            cookie,
            ORIGIN,
            status,
        )
        .await;
    }
    let empty = json!({"current":"Empty"});
    send(
        &router,
        "envelopes/4/delete",
        empty.clone(),
        "",
        ORIGIN,
        401,
    )
    .await;
    send(
        &router,
        "envelopes/4/delete",
        empty.clone(),
        cookie,
        ORIGIN,
        204,
    )
    .await;
    send(&router, "envelopes/4/delete", empty, cookie, ORIGIN, 412).await;
    assert_eq!(
        read(&router, cookie).await["envelopes"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    send(
        &router,
        "envelopes",
        json!({"month":"2026-02","name":"Empty","amount":0}),
        cookie,
        ORIGIN,
        201,
    )
    .await;
    let recreated = read(&router, cookie).await;
    assert_ne!(recreated["envelopes"][5]["id"], 4);
    assert_eq!(recreated["funds"], 90000);
}

#[test]
fn lan_requires_an_exact_private_address() {
    let bind = "192.168.0.97:3000".parse().unwrap();
    let origin = "http://192.168.0.97:3000";
    assert_eq!(session_cookie(bind, origin), Ok("budget_session"));
    assert!(!allowed_origin(origin, ORIGIN));
    assert!(session_cookie(bind, ORIGIN).is_err());
    assert!(session_cookie(bind, "https://192.168.0.97:3000").is_err());
    for addr in ["0.0.0.0:3000", "203.0.113.1:3000"] {
        assert!(session_cookie(addr.parse().unwrap(), &format!("http://{addr}")).is_err());
    }
    assert_eq!(
        session_cookie(
            "127.0.0.1:3000".parse().unwrap(),
            "https://budget.example.org"
        ),
        Ok("__Host-budget")
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn hosted_and_local_sessions(db: SqlitePool) {
    let hosted = "https://budget.example.org";
    let local = "http://localhost:3000";
    let mut app = App {
        db,
        hash: Argon2::default()
            .hash_password(b"test", &SaltString::generate(&mut rand_core::OsRng))
            .unwrap()
            .to_string(),
        origin: hosted.into(),
        cookie: "__Host-budget",
        allow_localhost: false,
        sessions: Default::default(),
    };
    let login = json!({"password":"test"});
    send(&routes(app.clone()), "login", login.clone(), "", local, 403).await;
    app.allow_localhost = true;
    let router = routes(app);
    for origin in [
        "http://localhost:5173",
        "http://localhost.example.org:3000",
        "https://other.example.org",
    ] {
        send(&router, "login", login.clone(), "", origin, 403).await;
    }
    let mut cookies = Vec::new();
    for origin in [hosted, local, ORIGIN] {
        let response = send(&router, "login", login.clone(), "", origin, 200).await;
        let header = response.headers()["set-cookie"].to_str().unwrap();
        assert_eq!(header.contains("; Secure"), origin == hosted);
        assert!(header.starts_with(if origin == hosted {
            "__Host-budget="
        } else {
            "budget_session="
        }));
        let cookie = header.split(';').next().unwrap();
        let request = HttpRequest::builder()
            .uri("/api/budget/2026-02")
            .header("host", origin.split_once("://").unwrap().1)
            .header("cookie", cookie)
            .body(Body::empty())
            .unwrap();
        assert_eq!(router.clone().oneshot(request).await.unwrap().status(), 200);
        cookies.push(cookie.to_owned());
    }
    let envelope = json!({"name":"Food","amount":0,"month":"2026-02"});
    send(
        &router,
        "envelopes",
        envelope.clone(),
        &cookies[1],
        hosted,
        401,
    )
    .await;
    send(&router, "envelopes", envelope, &cookies[1], local, 201).await;
    let result = send(&router, "logout", json!({}), &cookies[1], local, 200).await;
    assert!(result.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .starts_with("budget_session=;"));
    send(
        &router,
        "budget/2026-02",
        Value::Null,
        &cookies[1],
        local,
        401,
    )
    .await;
    let response = send(
        &router,
        "budget/2026-02",
        Value::Null,
        &cookies[0],
        hosted,
        200,
    )
    .await;
    let data: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap()).unwrap();
    assert_eq!(data["envelopes"][0]["name"], "Food");
}
