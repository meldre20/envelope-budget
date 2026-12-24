use crate::{budget::failure, App, Error};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use sqlx::{Sqlite, Transaction};

#[derive(Deserialize)]
pub struct Rename {
    current: String,
    name: String,
}
#[derive(Deserialize)]
pub struct Delete {
    current: String,
}

async fn checked<'a>(
    app: &'a App,
    id: i32,
    current: &str,
) -> Result<Transaction<'a, Sqlite>, Error> {
    let mut tx = app
        .db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(failure)?;
    let found = sqlx::query_scalar::<_, String>("SELECT name FROM envelope_catalog WHERE id=?1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?;
    if found.as_deref() != Some(current) {
        return Err(StatusCode::PRECONDITION_FAILED);
    }
    Ok(tx)
}

pub async fn rename(
    State(app): State<App>,
    Path(id): Path<i32>,
    Json(input): Json<Rename>,
) -> Result<StatusCode, Error> {
    let name = input.name.trim();
    if !(1..=256).contains(&name.chars().count()) || name.contains('\0') {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = checked(&app, id, &input.current).await?;
    let collision: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM envelope_labels
        WHERE lower(label)=lower(?1) AND id<>?2)",
    )
    .bind(name)
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .map_err(failure)?;
    if collision {
        return Err(StatusCode::CONFLICT);
    }
    // Move every historical row together. References from expenses stay intact.
    sqlx::query("UPDATE envelopes SET name=?1 WHERE retired=0 AND lower(name)=lower(?2)")
        .bind(name)
        .bind(&input.current)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
    sqlx::query("INSERT INTO envelope_aliases(previous_name,envelope_id) VALUES(?1,?2)")
        .bind(&input.current)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
    sqlx::query("DELETE FROM envelope_aliases WHERE previous_name=?1 AND envelope_id=?2")
        .bind(name)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
    tx.commit().await.map_err(failure)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete(
    State(app): State<App>,
    Path(id): Path<i32>,
    Json(input): Json<Delete>,
) -> Result<StatusCode, Error> {
    let mut tx = checked(&app, id, &input.current).await?;
    let (assigned, history): (bool, bool) =
        sqlx::query_as("SELECT assigned,history FROM envelope_safety WHERE id=?1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(failure)?;
    if history {
        return Err(StatusCode::CONFLICT);
    }
    if assigned {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    sqlx::query("DELETE FROM envelope_aliases WHERE envelope_id=?1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
    sqlx::query("UPDATE envelopes SET retired=1 WHERE retired=0 AND lower(name)=lower(?1)")
        .bind(input.current)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
    tx.commit().await.map_err(failure)?;
    Ok(StatusCode::NO_CONTENT)
}
