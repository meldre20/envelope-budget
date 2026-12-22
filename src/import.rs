use crate::{budget::failure, App, Error};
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
            && !self.notes.contains('\0')
            && (!self.spending || (self.cents < 0 && !self.envelope.trim().is_empty()))
    }
}

#[derive(Serialize)]
pub struct Summary {
    imported: u64,
    duplicates: u64,
}

pub async fn save(
    State(app): State<App>,
    Json(rows): Json<Vec<Row>>,
) -> Result<Json<Summary>, Error> {
    if rows.is_empty() || rows.len() > 50000 || !rows.iter().all(Row::valid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let input = serde_json::to_string(&rows).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut tx = app.db.begin().await.map_err(failure)?;
    // Preserve repeated purchases within a file. The review choice isn't part
    // of the identity, so reimporting cannot double count a prior decision.
    let imported = sqlx::query(
        r#"
        WITH source AS (
            SELECT item, ord, sha256(convert_to((item - 'spending')::text, 'UTF8')) AS fingerprint
            FROM jsonb_array_elements($1::jsonb) WITH ORDINALITY AS src(item, ord)
        )
        INSERT INTO goodbudget_history
            (posted,name,account,envelope,notes,kind,cents,spending,fingerprint,occurrence)
        SELECT (item->>'posted')::date, item->>'name', item->>'account',
               item->>'envelope', item->>'notes', item->>'kind',
               (item->>'cents')::bigint, (item->>'spending')::boolean, fingerprint,
               row_number() OVER (PARTITION BY fingerprint ORDER BY ord)
        FROM source ORDER BY fingerprint, ord
        ON CONFLICT (fingerprint,occurrence) DO NOTHING
    "#,
    )
    .bind(&input)
    .execute(&mut *tx)
    .await
    .map_err(failure)?
    .rows_affected();
    if imported > 0 {
        sqlx::query(
            r#"
            INSERT INTO envelopes(period,name,limit_cents)
            SELECT DISTINCT date_trunc('month',posted::timestamp)::date,envelope,0
            FROM goodbudget_history WHERE spending
            ORDER BY 1,2 ON CONFLICT DO NOTHING
        "#,
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
    }
    tx.commit().await.map_err(failure)?;
    Ok(Json(Summary {
        imported,
        duplicates: rows.len() as u64 - imported,
    }))
}
