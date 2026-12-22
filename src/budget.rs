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
    funds: Option<i64>,
    revision: i64,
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
    let funding: Option<(i64, i64)> =
        sqlx::query_as("SELECT funds_cents, revision FROM monthly_funds WHERE period=$1")
            .bind(date)
            .fetch_optional(&mut *tx)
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
    Ok(Json(Budget {
        envelopes,
        entries,
        funds: funding.map(|f| f.0),
        revision: funding.map_or(0, |f| f.1),
    }))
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
            || !(0..=9_999_999_900).contains(&self.amount)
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
    // New envelopes are empty. All funding changes go through one atomic operation.
    if input.amount != 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query("INSERT INTO envelopes(period,name,limit_cents) VALUES($1,$2,0)")
        .bind(date)
        .bind(input.name.trim())
        .execute(&app.db)
        .await
        .map_err(failure)?;
    Ok(StatusCode::CREATED)
}

pub async fn expense(
    State(app): State<App>,
    Json(input): Json<Input>,
) -> Result<StatusCode, Error> {
    use chrono::Datelike;
    let month = input.validate()?;
    if input.amount == 0 || input.name.trim().chars().count() > 45 {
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

#[derive(Deserialize)]
pub struct Funding {
    month: String,
    revision: i64,
    cash: i64,
    envelopes: Vec<Allocation>,
}

#[derive(Deserialize)]
struct Allocation {
    id: i32,
    spent: i64,
    remaining: i64,
}

impl Funding {
    fn total(&self) -> Result<i64, Error> {
        if !(0..=9_999_999_900).contains(&self.cash) {
            return Err(StatusCode::BAD_REQUEST);
        }
        let mut available = self.cash;
        let mut total = self.cash;
        for a in &self.envelopes {
            if a.spent < 0
                || a.remaining < 0
                || a.remaining > available
                || a.spent > 9_999_999_900 - a.remaining
            {
                return Err(StatusCode::BAD_REQUEST);
            }
            available -= a.remaining;
            total = total.checked_add(a.spent).ok_or(StatusCode::BAD_REQUEST)?;
        }
        Ok(total)
    }
}

pub async fn fund(State(app): State<App>, Json(input): Json<Funding>) -> Result<StatusCode, Error> {
    let month = period(&input.month)?;
    let total = input.total()?;
    let mut tx = app.db.begin().await.map_err(failure)?;
    // Reject stale edits instead of replacing another browser's allocations.
    let saved = sqlx::query(
        "INSERT INTO monthly_funds(period,funds_cents,revision) VALUES ($1,$2,1)
         ON CONFLICT (period) DO UPDATE SET funds_cents=excluded.funds_cents,
         revision=monthly_funds.revision+1 WHERE monthly_funds.revision=$3
         RETURNING revision",
    )
    .bind(month)
    .bind(total)
    .bind(input.revision)
    .fetch_optional(&mut *tx)
    .await
    .map_err(failure)?;
    if saved.is_none() {
        return Err(StatusCode::CONFLICT);
    }
    let current: Vec<(i32, i64)> = sqlx::query_as(
        "SELECT e.id,
            (COALESCE((SELECT sum(x.amount_cents) FROM expenses x WHERE x.envelope_id=e.id),0)
            - COALESCE((SELECT sum(h.cents) FROM goodbudget_history h
                WHERE h.spending AND h.posted>=e.period AND h.posted<e.period+interval '1 month'
                AND lower(h.envelope)=lower(e.name)),0))::bigint
         FROM envelopes e WHERE e.period=$1 ORDER BY e.id FOR UPDATE",
    )
    .bind(month)
    .fetch_all(&mut *tx)
    .await
    .map_err(failure)?;
    if current.len() != input.envelopes.len()
        || current
            .iter()
            .zip(&input.envelopes)
            .any(|(&(id, spent), a)| id != a.id || spent != a.spent)
    {
        return Err(StatusCode::CONFLICT);
    }
    let ids: Vec<_> = input.envelopes.iter().map(|a| a.id).collect();
    let amounts: Vec<_> = input
        .envelopes
        .iter()
        .map(|a| a.spent + a.remaining)
        .collect();
    sqlx::query(
        "UPDATE envelopes e SET limit_cents=v.amount
        FROM unnest($1::integer[], $2::bigint[]) AS v(id,amount) WHERE e.id=v.id AND e.period=$3",
    )
    .bind(ids)
    .bind(amounts)
    .bind(month)
    .execute(&mut *tx)
    .await
    .map_err(failure)?;
    tx.commit().await.map_err(failure)?;
    Ok(StatusCode::NO_CONTENT)
}

#[test]
fn funding_uses_current_cash_and_rejects_overassignment() {
    let mut funding = Funding {
        month: "2026-12".into(),
        revision: 0,
        cash: 10000,
        envelopes: vec![
            Allocation {
                id: 1,
                spent: 1500,
                remaining: 7000,
            },
            Allocation {
                id: 2,
                spent: 500,
                remaining: 3000,
            },
        ],
    };
    assert_eq!(funding.total(), Ok(12000));
    funding.envelopes[0].remaining += 1;
    assert_eq!(funding.total(), Err(StatusCode::BAD_REQUEST));
    funding.envelopes[0].remaining = -1;
    assert_eq!(funding.total(), Err(StatusCode::BAD_REQUEST));
}
