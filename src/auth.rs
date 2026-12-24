use crate::{App, Error};
use argon2::{
    password_hash::{rand_core::OsRng, SaltString},
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
};
use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::Next,
    response::Response,
    Json,
};
use serde::Deserialize;
use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Default)]
pub struct Sessions {
    active: HashMap<(&'static str, Uuid), Instant>,
    attempts: VecDeque<Instant>,
}

pub fn generate() -> Result<(), Box<dyn std::error::Error>> {
    let password = rpassword::prompt_password("New owner password: ")?;
    if password.is_empty()
        || password.len() > 256
        || password != rpassword::prompt_password("Confirm password: ")?
    {
        return Err("Passwords must match, be nonempty, and fit within 256 bytes".into());
    }
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|_| "Could not hash password")?;
    println!("{hash}");
    Ok(())
}

fn token(headers: &HeaderMap, name: &str) -> Option<Uuid> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            if key == name {
                Uuid::parse_str(value).ok()
            } else {
                None
            }
        })
}

pub fn local_host(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::HOST)?
        .to_str()
        .ok()
        .filter(|host| matches!(*host, "localhost:3000" | "127.0.0.1:3000"))
}

fn cookie_name(app: &App, headers: &HeaderMap) -> &'static str {
    // A proxy may rewrite Host. Use the validated Origin on writes and
    // prefer the secure cookie on same-origin reads without Origin.
    if app.allow_localhost && local_host(headers).is_some() {
        match headers.get(header::ORIGIN) {
            Some(origin) if origin.as_bytes().starts_with(b"http://") => return "budget_session",
            None if token(headers, app.cookie).is_none() => return "budget_session",
            _ => {}
        }
    }
    app.cookie
}

pub async fn require(State(app): State<App>, req: Request, next: Next) -> Result<Response, Error> {
    let name = cookie_name(&app, req.headers());
    let id = token(req.headers(), name).ok_or(StatusCode::UNAUTHORIZED)?;
    let valid = app
        .sessions
        .lock()
        .unwrap()
        .active
        .get(&(name, id))
        .is_some_and(|until| *until > Instant::now());
    if !valid {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(next.run(req).await)
}

#[derive(Deserialize)]
pub struct Credentials {
    password: String,
}

fn cookie(name: &str, value: &str, seconds: u32) -> HeaderMap {
    let secure = if name.starts_with("__Host-") {
        "; Secure"
    } else {
        ""
    };
    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        format!(
            "{}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={seconds}{secure}",
            name
        )
        .parse()
        .unwrap(),
    );
    headers
}

pub async fn login(
    State(app): State<App>,
    headers: HeaderMap,
    Json(input): Json<Credentials>,
) -> Result<HeaderMap, Error> {
    {
        let mut sessions = app.sessions.lock().unwrap();
        sessions
            .attempts
            .retain(|t| t.elapsed() < Duration::from_secs(60));
        if sessions.attempts.len() >= 6 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        sessions.attempts.push_back(Instant::now());
    }
    let hash = app.hash.clone();
    let ok = tokio::task::spawn_blocking(move || {
        input.password.len() <= 256
            && Argon2::default()
                .verify_password(
                    input.password.as_bytes(),
                    &PasswordHash::new(&hash).unwrap(),
                )
                .is_ok()
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if !ok {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let mut sessions = app.sessions.lock().unwrap();
    sessions.active.retain(|_, until| *until > Instant::now());
    let name = cookie_name(&app, &headers);
    let id = Uuid::new_v4();
    sessions
        .active
        .insert((name, id), Instant::now() + Duration::from_secs(43200));
    Ok(cookie(name, &id.to_string(), 43200))
}

pub async fn logout(State(app): State<App>, headers: HeaderMap) -> HeaderMap {
    let name = cookie_name(&app, &headers);
    if let Some(id) = token(&headers, name) {
        app.sessions.lock().unwrap().active.remove(&(name, id));
    }
    cookie(name, "", 0)
}
