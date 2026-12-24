mod auth;
mod backup;
mod budget;
mod envelopes;
mod import;
use axum::{
    extract::{DefaultBodyLimit, Request, State},
    http::{header, Method, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
    Router,
};
use sqlx::SqlitePool;
use std::{
    env,
    net::SocketAddrV4,
    sync::{Arc, Mutex},
};
use tower_http::services::ServeDir;

type Error = StatusCode;
#[derive(Clone)]
struct App {
    db: SqlitePool,
    hash: String,
    origin: String,
    cookie: &'static str,
    allow_localhost: bool,
    sessions: Arc<Mutex<auth::Sessions>>,
}

fn allowed_origin(configured: &str, incoming: &str) -> bool {
    if configured == incoming {
        return true;
    }
    match configured {
        "http://localhost:3000" | "http://127.0.0.1:3000" => {
            matches!(incoming, "http://localhost:3000" | "http://127.0.0.1:3000")
        }
        "http://localhost:5173" | "http://127.0.0.1:5173" => {
            matches!(incoming, "http://localhost:5173" | "http://127.0.0.1:5173")
        }
        _ => false,
    }
}

async fn guard(State(app): State<App>, req: Request, next: Next) -> Result<Response, Error> {
    if req.method() != Method::GET {
        let origin = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|h| h.to_str().ok())
            .ok_or(StatusCode::FORBIDDEN)?;
        let local = app.allow_localhost
            && auth::local_host(req.headers())
                .is_some_and(|host| origin.strip_prefix("http://") == Some(host));
        if !(local || allowed_origin(&app.origin, origin))
            || !req.headers().contains_key("x-budget")
        {
            return Err(StatusCode::FORBIDDEN);
        }
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    Ok(response)
}

fn session_cookie(bind: SocketAddrV4, origin: &str) -> Result<&'static str, &'static str> {
    if bind.ip().is_private() && bind.port() != 0 && origin == format!("http://{bind}") {
        return Ok("budget_session");
    }
    if !bind.ip().is_loopback() {
        return Err("LAN testing requires a private IPv4 address and matching http://IP:port APP_ORIGIN. For HTTPS keep BIND_ADDR on loopback behind a TLS proxy.");
    }
    match origin {
        "http://127.0.0.1:3000"
        | "http://localhost:3000"
        | "http://127.0.0.1:5173"
        | "http://localhost:5173" => Ok("budget_session"),
        s if s.starts_with("https://") => Ok("__Host-budget"),
        _ => Err("Use an HTTPS origin or a supported local development address"),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::args().nth(1).as_deref() == Some("hash-password") {
        return auth::generate();
    }
    let url = env::var("DATABASE_URL")?;
    let storage = backup::Storage::new(&url)?;
    if let Some(command) = env::args().nth(1) {
        return storage.command(&command, env::args().nth(2)).await;
    }
    let hash = env::var("OWNER_HASH")?;
    let parsed = argon2::PasswordHash::new(&hash).map_err(|_| "Invalid OWNER_HASH")?;
    if parsed.algorithm.as_str() != "argon2id" || parsed.hash.is_none() {
        return Err("Expected Argon2id hash".into());
    }
    let origin = env::var("APP_ORIGIN").unwrap_or_else(|_| "http://127.0.0.1:3000".into());
    let bind: SocketAddrV4 = env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".into())
        .parse()?;
    let cookie = session_cookie(bind, &origin)?;
    let allow_localhost = env::var("ALLOW_LOCALHOST")
        .unwrap_or_else(|_| "false".into())
        .parse::<bool>()?;
    if allow_localhost && (bind != "127.0.0.1:3000".parse()? || !origin.starts_with("https://")) {
        return Err(
            "ALLOW_LOCALHOST requires an HTTPS APP_ORIGIN and BIND_ADDR=127.0.0.1:3000".into(),
        );
    }
    if bind.ip().is_private() {
        eprintln!("Warning: LAN testing over HTTP exposes passwords and budget data to network interception.");
    }
    let _lock = storage.lock()?;
    storage.startup().await?;
    let db = SqlitePool::connect(&url).await?;
    sqlx::migrate!().run(&db).await?;
    let app = App {
        db,
        hash,
        origin,
        cookie,
        allow_localhost,
        sessions: Default::default(),
    };
    let router = routes(app);
    let listener = tokio::net::TcpListener::bind(bind).await?;
    println!("Listening on http://{bind}");
    axum::serve(listener, router).await?;
    Ok(())
}

fn routes(app: App) -> Router {
    let api = Router::new()
        .route("/budget/{month}", get(budget::read))
        .route("/envelopes", post(budget::envelope))
        .route("/envelopes/{id}/rename", post(envelopes::rename))
        .route("/envelopes/{id}/delete", post(envelopes::delete))
        .route("/expenses", post(budget::expense))
        .route("/expenses/{expense_id}", post(budget::edit_expense))
        .layer(DefaultBodyLimit::max(4096))
        .route(
            "/history/{id}",
            post(budget::edit_history).layer(DefaultBodyLimit::max(65536)),
        )
        .route(
            "/transactions/delete",
            post(budget::delete_transactions).layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .route(
            "/funding",
            post(budget::fund).layer(DefaultBodyLimit::max(1024 * 1024)),
        )
        .route(
            "/imports/goodbudget",
            post(import::save).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .route(
            "/imports/goodbudget/preview",
            post(import::preview).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .route_layer(middleware::from_fn_with_state(app.clone(), auth::require))
        .route(
            "/login",
            post(auth::login).layer(DefaultBodyLimit::max(4096)),
        )
        .route("/logout", post(auth::logout))
        .layer(middleware::from_fn_with_state(app.clone(), guard));
    Router::new()
        .nest("/api", api)
        .fallback_service(ServeDir::new("frontend/dist"))
        .with_state(app)
}

#[cfg(test)]
mod tests;
