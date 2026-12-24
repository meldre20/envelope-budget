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
    spent: i64,
    lifetime: i64,
    assigned: bool,
    history: bool,
}
#[derive(Serialize, sqlx::FromRow)]
struct Expense {
    expense_id: Option<i64>,
    import_id: Option<i64>,
    revision: Option<i64>,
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
                "Database operation failed, code {:?}, constraint {:?}",
                db.code(),
                db.constraint()
            );
        } else {
            eprintln!("Database operation failed, no code");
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
    let funding: Option<(i64, i64)> = sqlx::query_as(
        "SELECT funds_cents, revision FROM monthly_funds ORDER BY period DESC LIMIT 1",
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(failure)?;
    let envelopes = sqlx::query_as("SELECT l.*,s.assigned,s.history FROM live_envelopes l JOIN envelope_safety s USING(id) ORDER BY l.id")
        .fetch_all(&mut *tx)
        .await
        .map_err(failure)?;
    let entries = sqlx::query_as(
        "SELECT c.id AS id, x.merchant AS name,
                x.amount_cents AS amount, x.day AS date, '' AS account,
                '' AS notes, e.name AS envelope, '' AS kind, x.id AS sequence, '' AS details,
                x.id AS expense_id, x.revision AS revision,NULL AS import_id
         FROM expenses x JOIN envelopes e ON e.id=x.envelope_id
         JOIN envelope_catalog c ON lower(c.name)=lower(e.name)
         WHERE e.period=?1 AND x.deleted=0
         UNION ALL
         SELECT coalesce(e.id,-1), h.name, -h.cents, CAST(substr(h.posted,9) AS INTEGER),
                h.account,h.notes,h.envelope,h.kind,h.id,h.details,NULL,h.revision,h.id
         FROM active_history h LEFT JOIN envelope_catalog e
           ON h.spending AND lower(e.name)=lower(h.envelope)
         WHERE h.posted >= ?1 AND h.posted < date(?1,'+1 month')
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
    input.validate()?;
    // New envelopes are empty. All funding changes go through one atomic operation.
    if input.amount != 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let created = sqlx::query(
        "INSERT INTO envelopes(period,name,limit_cents)
         SELECT period,?1,0 FROM balance_anchor
         WHERE NOT EXISTS (SELECT 1 FROM envelope_labels WHERE lower(label)=lower(?1))",
    )
    .bind(input.name.trim())
    .execute(&app.db)
    .await
    .map_err(failure)?;
    if created.rows_affected() == 0 {
        return Err(StatusCode::CONFLICT);
    }
    Ok(StatusCode::CREATED)
}

// Manual purchases still use a dated foreign key. Materialize it only when needed.
async fn dated_envelope(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: i32,
    month: NaiveDate,
) -> Result<i32, Error> {
    sqlx::query(
        "INSERT INTO envelopes(period,name,limit_cents)
        SELECT ?1,name,0 FROM envelope_catalog WHERE id=?2 ON CONFLICT DO NOTHING",
    )
    .bind(month)
    .bind(id)
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    sqlx::query_scalar(
        "SELECT e.id FROM open_envelopes e JOIN envelope_catalog c
        ON lower(c.name)=lower(e.name) WHERE e.period=?1 AND c.id=?2",
    )
    .bind(month)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(failure)?
    .ok_or(StatusCode::CONFLICT)
}

pub async fn expense(
    State(app): State<App>,
    Json(input): Json<Input>,
) -> Result<StatusCode, Error> {
    let (month, day, id) = input.purchase()?;
    let mut tx = app
        .db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(failure)?;
    let id = dated_envelope(&mut tx, id, month).await?;
    let result = sqlx::query(
        "INSERT INTO expenses(envelope_id,merchant,amount_cents,day)
         SELECT id,?1,?2,?3 FROM envelopes WHERE id=?4 AND period=?5",
    )
    .bind(input.name.trim())
    .bind(input.amount)
    .bind(day as i32)
    .bind(id)
    .bind(month)
    .execute(&mut *tx)
    .await
    .map_err(failure)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    tx.commit().await.map_err(failure)?;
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
        let mut available = i128::from(self.cash);
        let mut total = self.cash;
        for a in &self.envelopes {
            if a.spent < 0
                || a.remaining < -a.spent
                || a.remaining > 9_999_999_900
                || a.remaining > 9_999_999_900 - a.spent
            {
                return Err(StatusCode::BAD_REQUEST);
            }
            available -= i128::from(a.remaining);
            total = total.checked_add(a.spent).ok_or(StatusCode::BAD_REQUEST)?;
        }
        if available < 0 {
            return Err(StatusCode::BAD_REQUEST);
        }
        Ok(total)
    }
}

pub async fn fund(State(app): State<App>, Json(input): Json<Funding>) -> Result<StatusCode, Error> {
    let total = input.total()?;
    let mut tx = app
        .db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(failure)?;
    let month: NaiveDate = sqlx::query_scalar("SELECT period FROM balance_anchor")
        .fetch_one(&mut *tx)
        .await
        .map_err(failure)?;
    // Reject stale edits instead of replacing another browser's allocations.
    let saved = sqlx::query(
        "INSERT INTO monthly_funds(period,funds_cents,revision) VALUES (?1,?2,1)
         ON CONFLICT (period) DO UPDATE SET funds_cents=excluded.funds_cents,
         revision=monthly_funds.revision+1 WHERE monthly_funds.revision=?3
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
    let current: Vec<(i32, i64, i64)> =
        sqlx::query_as("SELECT id,spent,amount-spent FROM live_envelopes ORDER BY id")
            .fetch_all(&mut *tx)
            .await
            .map_err(failure)?;
    if current.len() != input.envelopes.len()
        || current
            .iter()
            .zip(&input.envelopes)
            .any(|(&(id, spent, _), a)| id != a.id || spent != a.spent)
    {
        return Err(StatusCode::CONFLICT);
    }
    // Existing deficits may be carried forward or reduced, never created or deepened.
    if current
        .iter()
        .zip(&input.envelopes)
        .any(|(&(_, _, remaining), a)| a.remaining < remaining.min(0))
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    for allocation in input.envelopes {
        sqlx::query(
            "INSERT INTO envelopes(period,name,limit_cents)
              SELECT ?3,name,?1 FROM envelope_catalog WHERE id=?2
              ON CONFLICT(period,lower(name)) WHERE retired=0 DO UPDATE SET limit_cents=excluded.limit_cents",
        )
        .bind(allocation.spent + allocation.remaining)
        .bind(allocation.id)
        .bind(month)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
    }
    tx.commit().await.map_err(failure)?;
    Ok(StatusCode::NO_CONTENT)
}

#[test]
fn funding_uses_current_cash_and_rejects_overassignment() {
    let mut funding = Funding {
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
    funding.envelopes[0].remaining = 10500;
    funding.envelopes[1].remaining = -500;
    assert_eq!(funding.total(), Ok(12000));
    funding.envelopes[1].remaining = -501;
    assert_eq!(funding.total(), Err(StatusCode::BAD_REQUEST));
}

impl Input {
    fn purchase(&self) -> Result<(NaiveDate, u32, i32), Error> {
        use chrono::Datelike;
        let month = self.validate()?;
        if self.amount == 0 || self.name.trim().chars().count() > 45 {
            return Err(StatusCode::BAD_REQUEST);
        }
        let day = self.date.ok_or(StatusCode::BAD_REQUEST)?;
        month.with_day(day).ok_or(StatusCode::BAD_REQUEST)?;
        let id = self.id.ok_or(StatusCode::BAD_REQUEST)?;

        Ok((month, day, id))
    }
}

#[derive(Deserialize)]
pub struct Edit {
    revision: i64,
    #[serde(flatten)]
    purchase: Input,
}

pub async fn edit_expense(
    State(app): State<App>,
    Path(expense_id): Path<i64>,
    Json(edit): Json<Edit>,
) -> Result<StatusCode, Error> {
    let input = edit.purchase;
    let (month, day, envelope) = input.purchase()?;
    let mut tx = app
        .db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(failure)?;
    let envelope = dated_envelope(&mut tx, envelope, month).await?;
    // Check both the version and destination in the same statement as the write.
    let result = sqlx::query(
        "UPDATE expenses SET merchant=?1,amount_cents=?2,day=?3,envelope_id=?4,revision=revision+1
         WHERE deleted=0 AND id=?5 AND revision=?6 AND EXISTS
         (SELECT 1 FROM envelopes WHERE id=?4 AND period=?7)",
    )
    .bind(input.name.trim())
    .bind(input.amount)
    .bind(day as i32)
    .bind(envelope)
    .bind(expense_id)
    .bind(edit.revision)
    .bind(month)
    .execute(&mut *tx)
    .await
    .map_err(failure)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::CONFLICT);
    }
    tx.commit().await.map_err(failure)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct HistoryEdit {
    month: String,
    date: u32,
    revision: i64,
    name: String,
    amount: i64,
    id: i32,
    account: String,
    notes: String,
    envelope: String,
}

pub async fn edit_history(
    State(app): State<App>,
    Path(id): Path<i64>,
    Json(edit): Json<HistoryEdit>,
) -> Result<StatusCode, Error> {
    use chrono::Datelike;
    let month = period(&edit.month)?;
    let posted = month.with_day(edit.date).ok_or(StatusCode::BAD_REQUEST)?;
    let spending = edit.id != -1;
    if edit.name.trim().is_empty()
        || edit.notes.len() > 8192
        || edit.notes.contains('\0')
        || [&edit.name, &edit.account, &edit.envelope]
            .iter()
            .any(|s| s.chars().count() > 256 || s.contains('\0'))
        || !(-9_999_999_900..=9_999_999_900).contains(&edit.amount)
        || (spending && edit.amount <= 0)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = app
        .db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(failure)?;
    let envelope = if spending {
        sqlx::query_scalar::<_, String>("SELECT name FROM envelope_catalog WHERE id=?1")
            .bind(edit.id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(failure)?
            .ok_or(StatusCode::CONFLICT)?
    } else {
        edit.envelope
    };
    let correction = serde_json::json!({
        "name":edit.name.trim(),"posted":posted.to_string(),"account":edit.account,
        "notes":edit.notes,"envelope":envelope,"cents":-edit.amount,"spending":spending
    });
    let result = sqlx::query(
        "UPDATE goodbudget_history SET correction=?1,revision=revision+1
        WHERE id=?2 AND revision=?3 AND deleted=0",
    )
    .bind(correction.to_string())
    .bind(id)
    .bind(edit.revision)
    .execute(&mut *tx)
    .await
    .map_err(failure)?;
    if result.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }
    tx.commit().await.map_err(failure)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Manual,
    Imported,
}

#[derive(Deserialize, Serialize)]
struct Target {
    source: Source,
    id: i64,
    revision: i64,
}

#[derive(Deserialize)]
pub struct Selection {
    month: String,
    items: Vec<Target>,
}

pub async fn delete_transactions(
    State(app): State<App>,
    Json(selection): Json<Selection>,
) -> Result<StatusCode, Error> {
    let month = period(&selection.month)?;
    if selection.items.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let items = serde_json::to_string(&selection.items).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut tx = app
        .db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(failure)?;
    let mut changed = 0;
    for query in [
        "UPDATE expenses SET deleted=1,revision=revision+1 WHERE deleted=0
         AND envelope_id IN (SELECT id FROM envelopes WHERE period=?1)
         AND (id,revision) IN (SELECT value->>'id',value->>'revision' FROM json_each(?2)
                              WHERE value->>'source'='manual')",
        "UPDATE goodbudget_history SET deleted=1,revision=revision+1
         WHERE (id,revision) IN (SELECT h.id,h.revision FROM active_history h
           JOIN json_each(?2) j ON h.id=(j.value->>'id') AND h.revision=(j.value->>'revision')
           WHERE j.value->>'source'='imported' AND h.posted>=?1 AND h.posted<date(?1,'+1 month'))",
    ] {
        changed += sqlx::query(query)
            .bind(month)
            .bind(&items)
            .execute(&mut *tx)
            .await
            .map_err(failure)?
            .rows_affected();
    }
    if changed != selection.items.len() as u64 {
        return Err(StatusCode::CONFLICT);
    }
    tx.commit().await.map_err(failure)?;
    Ok(StatusCode::NO_CONTENT)
}
