use crate::{App, Error};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Serialize, sqlx::FromRow)]
struct Envelope {
    id: i32,
    name: String,
    amount: i64,
}
#[derive(Serialize, sqlx::FromRow)]
struct Expense {
    id: i32,
    name: String,
    amount: i64,
    date: i32,
    account: String,
    notes: String,
    envelope: String,
    kind: String,
    details: String,
}
#[derive(Serialize)]
pub struct Budget {
    envelopes: Vec<Envelope>,
    entries: Vec<Expense>,
}

fn period(month: &str) -> Result<NaiveDate, Error> {
    let date = NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d")
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if month.len() != 7 || date.format("%Y-%m").to_string() != month {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(date)
}

pub(crate) fn failure(e: sqlx::Error) -> Error {
    if e.as_database_error()
        .is_some_and(|err| err.is_unique_violation())
    {
        StatusCode::CONFLICT
    } else {
        if let Some(db) = e.as_database_error() {
            eprintln!(
                "Database operation failed, SQLSTATE {:?}, constraint {:?}",
                db.code(),
                db.constraint()
            );
        } else {
            eprintln!("Database operation failed, no SQLSTATE");
        }
        StatusCode::INTERNAL_SERVER_ERROR
    }
}

pub async fn read(
    State(app): State<App>,
    Path(month): Path<String>,
) -> Result<Json<Budget>, Error> {
    let date = period(&month)?;
    let mut tx = app.db.begin().await.map_err(failure)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
    let envelopes = sqlx::query_as(
        "SELECT id,name,limit_cents AS amount FROM envelopes WHERE period=$1 ORDER BY id",
    )
    .bind(date)
    .fetch_all(&mut *tx)
    .await
    .map_err(failure)?;
    let entries = sqlx::query_as(
        "SELECT x.envelope_id AS id, x.merchant AS name,
                x.amount_cents AS amount, x.day AS date, '' AS account,
                '' AS notes, e.name AS envelope, '' AS kind, x.id::bigint AS sequence, '' AS details
         FROM expenses x JOIN envelopes e ON e.id=x.envelope_id
         WHERE e.period=$1
         UNION ALL
         SELECT coalesce(e.id,-1), h.name, -h.cents, extract(day FROM h.posted)::integer,
                h.account,h.notes,h.envelope,h.kind,h.id,h.details
         FROM goodbudget_history h LEFT JOIN envelopes e
           ON h.spending AND e.period=$1 AND lower(e.name)=lower(h.envelope)
         WHERE h.posted >= $1 AND h.posted < $1::date + interval '1 month'
         ORDER BY 4 DESC, 9 DESC",
    )
    .bind(date)
    .fetch_all(&mut *tx)
    .await
    .map_err(failure)?;
    tx.commit().await.map_err(failure)?;
    Ok(Json(Budget { envelopes, entries }))
}

#[derive(Deserialize)]
pub struct Input {
    month: String,
    name: String,
    amount: i64,
    id: Option<i32>,
    date: Option<u32>,
}
impl Input {
    fn validate(&self) -> Result<NaiveDate, Error> {
        if !(1..=256).contains(&self.name.trim().chars().count())
            || self.name.contains('\0')
            || !(1..=9_999_999_900).contains(&self.amount)
        {
            return Err(StatusCode::BAD_REQUEST);
        }
        period(&self.month)
    }
}

pub async fn envelope(
    State(app): State<App>,
    Json(input): Json<Input>,
) -> Result<StatusCode, Error> {
    let date = input.validate()?;
    let result = sqlx::query(
        "INSERT INTO envelopes(period,name,limit_cents) VALUES($1,$2,$3)
    ON CONFLICT (period,lower(name)) DO UPDATE SET limit_cents=excluded.limit_cents
    WHERE envelopes.limit_cents=0",
    )
    .bind(date)
    .bind(input.name.trim())
    .bind(input.amount)
    .execute(&app.db)
    .await
    .map_err(failure)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::CONFLICT);
    }
    Ok(StatusCode::CREATED)
}

pub async fn expense(
    State(app): State<App>,
    Json(input): Json<Input>,
) -> Result<StatusCode, Error> {
    use chrono::Datelike;
    let month = input.validate()?;
    if input.name.trim().chars().count() > 45 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let day = input.date.ok_or(StatusCode::BAD_REQUEST)?;
    month.with_day(day).ok_or(StatusCode::BAD_REQUEST)?;
    let id = input.id.ok_or(StatusCode::BAD_REQUEST)?;
    let result = sqlx::query(
        "INSERT INTO expenses(envelope_id,merchant,amount_cents,day)
         SELECT id,$1,$2,$3 FROM envelopes WHERE id=$4 AND period=$5",
    )
    .bind(input.name.trim())
    .bind(input.amount)
    .bind(day as i32)
    .bind(id)
    .bind(month)
    .execute(&app.db)
    .await
    .map_err(failure)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(StatusCode::CREATED)
}

#[test]
fn checks_months() {
    assert!(period("2026-02").is_ok());
    assert!(period("2026-13").is_err());
    assert!(period("2026-2").is_err());
}
