use crate::App;
use axum::{extract::State, http::StatusCode, Json};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct Row {
    posted: String,
    name: String,
    account: String,
    envelope: String,
    notes: String,
    kind: String,
    cents: i64,
    spending: bool,
    #[serde(default)]
    details: String,
}

impl Row {
    fn valid(&self) -> bool {
        let date = NaiveDate::parse_from_str(&self.posted, "%Y-%m-%d");
        date.is_ok_and(|d| {
            d.to_string() == self.posted
                && self.posted.len() == 10
                && self.posted.as_str() >= "0001-01-01"
        }) && (-9_999_999_900..=9_999_999_900).contains(&self.cents)
            && !self.name.trim().is_empty()
            && [&self.name, &self.account, &self.envelope, &self.kind]
                .iter()
                .all(|s| s.chars().count() <= 256 && !s.contains('\0'))
            && self.notes.len() <= 8192
            && self.details.len() <= 8192
            && !self.details.contains('\0')
            && !self.notes.contains('\0')
            && (!self.spending || (self.cents < 0 && !self.envelope.trim().is_empty()))
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Summary {
    imported: i64,
    duplicates: i64,
    new_envelopes: i64,
    manual_matches: i64,
    changed_choices: i64,
}

type Problem = (StatusCode, String);
fn database(stage: &'static str) -> impl Fn(sqlx::Error) -> Problem {
    move |err| {
        let code = err
            .as_database_error()
            .and_then(|e| e.code())
            .map(|s| s.into_owned())
            .unwrap_or_else(|| "connection or driver error".into());
        let message = format!("Goodbudget: {stage} failed ({code}).");
        eprintln!("{message}");
        (StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

pub async fn save(
    State(app): State<App>,
    Json(rows): Json<Vec<Row>>,
) -> Result<Json<Summary>, Problem> {
    process(app, rows, false).await
}

pub async fn preview(
    State(app): State<App>,
    Json(rows): Json<Vec<Row>>,
) -> Result<Json<Summary>, Problem> {
    process(app, rows, true).await
}

async fn process(app: App, rows: Vec<Row>, preview: bool) -> Result<Json<Summary>, Problem> {
    if rows.is_empty() || rows.len() > 50000 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Goodbudget: expected 1–50,000 transactions.".into(),
        ));
    }
    if let Some(index) = rows.iter().position(|r| !r.valid()) {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Goodbudget: invalid data in record {}.", index + 2),
        ));
    }
    let input = serde_json::to_string(&rows)
        .map_err(|_| (StatusCode::BAD_REQUEST, "Goodbudget: invalid input.".into()))?;
    let mut tx = app
        .db
        .begin_with(if preview { "BEGIN" } else { "BEGIN IMMEDIATE" })
        .await
        .map_err(database("connection"))?;
    // Match the generated history key. Choices and split details can change on reimport.
    sqlx::query(
        r#"
        CREATE TEMP TABLE gb_batch AS
        WITH src AS (
            SELECT key AS ord, value->>'posted' AS posted, value->>'name' AS name,
                   value->>'account' AS account, value->>'envelope' AS envelope,
                   value->>'notes' AS notes, value->>'kind' AS kind,
                   value->>'cents' AS cents, value->>'spending' AS spending,
                   value->>'details' AS details
            FROM json_each(?1)
        ), keyed AS (
            SELECT *, json_array(posted,name,account,envelope,notes,kind,cents) AS fingerprint
            FROM src
        )
        SELECT *, row_number() OVER (PARTITION BY fingerprint ORDER BY ord) AS occurrence
        FROM keyed
    "#,
    )
    .bind(input)
    .execute(&mut *tx)
    .await
    .map_err(database("preparing records"))?;
    let mut summary: Summary = sqlx::query_as(
        r#"
        SELECT count(*) FILTER (WHERE h.id IS NULL) AS imported,
               count(h.id) AS duplicates,
               count(DISTINCT lower(b.envelope))
                 FILTER (WHERE h.id IS NULL AND b.spending AND catalog.id IS NULL) AS new_envelopes,
               count(*) FILTER (WHERE h.id IS NULL AND b.spending AND EXISTS (
                 SELECT 1 FROM expenses x WHERE x.deleted=0 AND x.envelope_id=e.id
                 AND x.day=CAST(substr(b.posted,9) AS INTEGER) AND x.amount_cents=-b.cents
                 AND lower(x.merchant)=lower(b.name))) AS manual_matches,
               count(*) FILTER (WHERE h.spending<>b.spending) AS changed_choices
        FROM gb_batch b
        LEFT JOIN goodbudget_history h USING (fingerprint,occurrence)
        LEFT JOIN envelope_labels catalog ON lower(catalog.label)=lower(b.envelope)
        LEFT JOIN open_envelopes e ON e.period=date(b.posted,'start of month')
           AND lower(e.name)=lower(catalog.name)
    "#,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(database("checking existing transactions"))?;
    if preview {
        tx.rollback().await.map_err(database("ending preview"))?;
        return Ok(Json(summary));
    }
    // Backfill previously discarded split metadata, without changing prior choices.
    sqlx::query(
        "UPDATE goodbudget_history AS h SET details=b.details FROM gb_batch b
      WHERE h.fingerprint=b.fingerprint AND h.occurrence=b.occurrence
      AND h.details='' AND b.details<>''",
    )
    .execute(&mut *tx)
    .await
    .map_err(database("restoring details"))?;
    let inserted = sqlx::query(
        r#"
        INSERT INTO goodbudget_history
          (posted,name,account,envelope,notes,kind,cents,spending,details,occurrence)
        SELECT posted,name,account,envelope,notes,kind,cents,spending,details,occurrence
        FROM gb_batch ORDER BY fingerprint,occurrence
        ON CONFLICT (fingerprint,occurrence) DO NOTHING
    "#,
    )
    .execute(&mut *tx)
    .await
    .map_err(database("saving history"))?
    .rows_affected();
    summary.imported = inserted as i64;
    summary.duplicates = rows.len() as i64 - summary.imported;
    sqlx::query(
        r#"
        INSERT INTO envelopes(period,name,limit_cents)
        SELECT DISTINCT a.period,h.envelope,0
        FROM gb_batch b JOIN goodbudget_history h USING(fingerprint,occurrence)
        CROSS JOIN balance_anchor a
        WHERE h.spending AND h.deleted=0 AND h.correction IS NULL
        AND NOT EXISTS(SELECT 1 FROM envelope_labels c WHERE lower(c.label)=lower(h.envelope))
        ORDER BY 1,2 ON CONFLICT DO NOTHING
    "#,
    )
    .execute(&mut *tx)
    .await
    .map_err(database("creating envelopes"))?;
    sqlx::query("DROP TABLE temp.gb_batch")
        .execute(&mut *tx)
        .await
        .map_err(database("clearing batch"))?;
    tx.commit().await.map_err(database("commit"))?;
    Ok(Json(summary))
}
