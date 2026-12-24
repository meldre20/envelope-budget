use chrono::Utc;
use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection};
use std::{
    env,
    fs::{self, File, OpenOptions},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};
use uuid::Uuid;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const KEEP: usize = 10;
const DATE: &str = "%Y%m%dT%H%M%S%9fZ";

fn startup_copy(path: &Path) -> bool {
    path.file_stem()
        .and_then(|s| s.to_str())
        .and_then(|name| name.strip_prefix("startup-"))
        .and_then(|name| name.split_once('-'))
        .is_some_and(|(date, id)| {
            chrono::NaiveDateTime::parse_from_str(date, DATE).is_ok() && Uuid::parse_str(id).is_ok()
        })
}

pub struct Storage {
    db: PathBuf,
    directory: PathBuf,
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

async fn open(path: &Path, readonly: bool) -> Result<SqliteConnection> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .read_only(readonly);
    Ok(SqliteConnection::connect_with(&options).await?)
}

async fn verify(conn: &mut SqliteConnection) -> Result<()> {
    let result: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&mut *conn)
        .await?;
    if result != "ok"
        || sqlx::query("PRAGMA foreign_key_check")
            .fetch_optional(conn)
            .await?
            .is_some()
    {
        return Err("SQLite integrity check failed".into());
    }
    Ok(())
}

// SQLite includes committed WAL changes and produces a standalone database.
async fn snapshot(source: &Path, directory: &Path, readonly: bool) -> Result<Stage> {
    let path = directory.join(format!(".snapshot-{}.db", Uuid::new_v4()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    let stage = Stage(path);
    let mut conn = open(source, readonly).await?;
    sqlx::query("VACUUM INTO ?")
        .bind(stage.0.to_str().ok_or("Invalid backup path")?)
        .execute(&mut conn)
        .await?;
    conn.close().await?;
    let mut copy = open(&stage.0, true).await?;
    verify(&mut copy).await?;
    copy.close().await?;
    Ok(stage)
}

fn publish(stage: Stage, target: &Path) -> Result<()> {
    File::open(&stage.0)?.sync_all()?;
    fs::rename(&stage.0, target)?;
    File::open(target.parent().unwrap())?.sync_all()?;
    Ok(())
}

impl Storage {
    pub fn new(url: &str) -> Result<Self> {
        let options = url.parse::<SqliteConnectOptions>()?;
        let path = env::current_dir()?.join(options.get_filename());
        if path.is_symlink() {
            return Err("Use the real database path instead of a symlink".into());
        }
        let db = path
            .parent()
            .ok_or("Missing database directory")?
            .canonicalize()?
            .join(path.file_name().ok_or("Missing database name")?);
        let directory = match env::var_os("BUDGET_BACKUP_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => {
                let state = env::var_os("XDG_STATE_HOME")
                    .map(PathBuf::from)
                    .or_else(|| {
                        env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state"))
                    })
                    .ok_or("Set BUDGET_BACKUP_DIR or HOME")?;
                state
                    .join("envelope-budget/backups")
                    .join(db.file_name().unwrap())
            }
        };
        Ok(Self { db, directory })
    }

    pub fn lock(&self) -> Result<File> {
        let mut name = self.db.as_os_str().to_owned();
        name.push(".lock");
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(name)?;
        file.try_lock()
            .map_err(|_| "Stop Envelope Budget before changing the database")?;
        Ok(file)
    }

    fn prepare(&self) -> Result<()> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.directory)?;
        let info = self.directory.symlink_metadata()?;
        if !info.is_dir() || info.permissions().mode() & 0o077 != 0 {
            return Err("Choose a private backup directory with permissions 0700".into());
        }
        Ok(())
    }

    fn list(&self, prefix: &str) -> Result<Vec<PathBuf>> {
        self.prepare()?;
        let mut files = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if entry.file_type()?.is_file()
                && name.starts_with(prefix)
                && name.ends_with(".db")
                && !name.starts_with('.')
            {
                files.push(entry.path());
            }
        }
        files.sort_unstable();
        files.reverse();
        Ok(files)
    }

    async fn save(&self, kind: &str) -> Result<()> {
        self.prepare()?;
        // Closing a writable connection lets SQLite checkpoint and remove WAL sidecars before replacement.
        let stage = snapshot(&self.db, &self.directory, kind != "pre-restore").await?;
        let name = format!("{}-{}-{}.db", kind, Utc::now().format(DATE), Uuid::new_v4());
        let target = self.directory.join(name);
        publish(stage, &target)?;
        eprintln!("Saved {}", target.display());
        Ok(())
    }

    pub async fn startup(&self) -> Result<()> {
        if self.db.try_exists()? && self.db.metadata()?.len() > 0 {
            self.save("startup").await?;
            for old in self
                .list("startup-")?
                .into_iter()
                .filter(|p| startup_copy(p) && p != &self.db)
                .skip(KEEP)
            {
                fs::remove_file(old)?;
            }
        }
        Ok(())
    }

    async fn restore(&self, source: &Path) -> Result<()> {
        let stage = snapshot(source, self.db.parent().unwrap(), true).await?;
        let mut conn = open(&stage.0, false).await?;
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM sqlite_schema WHERE type='table'
             AND name IN ('envelopes','expenses','monthly_funds','goodbudget_history')",
        )
        .fetch_one(&mut conn)
        .await?;
        if count != 4 {
            return Err("Expected an Envelope Budget backup".into());
        }
        sqlx::migrate!().run(&mut conn).await?;
        verify(&mut conn).await?;
        conn.close().await?;
        if self.db.try_exists()? && self.db.metadata()?.len() > 0 {
            self.save("pre-restore").await?;
        }
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut name = self.db.as_os_str().to_owned();
            name.push(suffix);
            if Path::new(&name).try_exists()? {
                return Err("SQLite sidecar files remain. Close other database connections before restoring".into());
            }
        }
        publish(stage, &self.db)?;
        eprintln!("Restored {}", self.db.display());
        Ok(())
    }

    pub async fn command(&self, command: &str, arg: Option<String>) -> Result<()> {
        match (command, arg) {
            ("backups", None) => {
                for file in self.list("")? {
                    println!("{}", file.display());
                }
                Ok(())
            }
            ("backup", None) => self.save("manual").await,
            ("restore", Some(file)) if env::args().len() == 3 => {
                let _lock = self.lock()?;
                self.restore(Path::new(&file)).await
            }
            _ => Err("Usage: ./start.sh backup | backups | restore FILE".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(Storage);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.0.db.parent().unwrap());
        }
    }

    async fn sample() -> Result<Fixture> {
        let root = env::temp_dir().join(Uuid::new_v4().to_string());
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let fixture = Fixture(Storage {
            db: root.join("sample.db"),
            directory: root.join("copies"),
        });
        File::create(&fixture.0.db)?;
        let mut conn = open(&fixture.0.db, false).await?;
        sqlx::migrate!().run(&mut conn).await?;
        sqlx::raw_sql("INSERT INTO monthly_funds(period,funds_cents) VALUES ('2026-02-01',50000);
            INSERT INTO envelopes(id,period,name,limit_cents) VALUES (1,'2026-02-01','Food',20000);
            INSERT INTO expenses(envelope_id,merchant,amount_cents,day) VALUES (1,'Cafe',250,3);
            INSERT INTO goodbudget_history(posted,name,account,envelope,notes,kind,cents,spending,occurrence)
            VALUES ('2026-02-04','Shop','Cash','Food','','Expense',-450,1,1);").execute(&mut conn).await?;
        conn.close().await?;
        Ok(fixture)
    }

    async fn read(path: &Path) -> Result<(i64, i64, String, i64, String, i64)> {
        let mut conn = open(path, true).await?;
        let row = sqlx::query_as(
            "SELECT funds_cents-spent,amount-spent,merchant,amount_cents,fingerprint,occurrence
            FROM monthly_funds,live_envelopes,expenses,goodbudget_history",
        )
        .fetch_one(&mut conn)
        .await?;
        conn.close().await?;
        Ok(row)
    }

    #[tokio::test]
    async fn recovery_preserves_both_versions() -> Result<()> {
        let fixture = sample().await?;
        let s = &fixture.0;
        let original = read(&s.db).await?;
        assert_eq!((original.0, original.1), (49300, 19300));
        let mut writer = open(&s.db, false).await?;
        sqlx::query("PRAGMA journal_mode=WAL")
            .execute(&mut writer)
            .await?;
        s.startup().await?;
        writer.close().await?;
        let backup = s.list("startup-")?.remove(0);
        assert_eq!(backup.metadata()?.permissions().mode() & 0o777, 0o600);
        let mut conn = open(&s.db, false).await?;
        sqlx::raw_sql(
            "UPDATE expenses SET amount_cents=125; UPDATE goodbudget_history SET name='Market';",
        )
        .execute(&mut conn)
        .await?;
        conn.close().await?;
        let changed = read(&s.db).await?;
        assert_ne!(original, changed);
        s.restore(&backup).await?;
        assert_eq!(read(&s.db).await?, original);
        assert_eq!(read(&s.list("pre-restore-")?[0]).await?, changed);
        Ok(())
    }

    #[tokio::test]
    async fn rejects_invalid_input_and_limits_startup_copies() -> Result<()> {
        let fixture = sample().await?;
        let s = &fixture.0;
        let _lock = s.lock()?;
        assert!(s.lock().is_err());
        let original = read(&s.db).await?;
        let invalid = s.db.with_extension("invalid");
        fs::write(&invalid, b"invalid")?;
        assert!(s.restore(&invalid).await.is_err());
        assert_eq!(read(&s.db).await?, original);
        s.save("manual").await?;
        for _ in 0..KEEP + 2 {
            s.startup().await?;
        }
        assert_eq!(s.list("startup-")?.len(), KEEP);
        assert_eq!(s.list("manual-")?.len(), 1);
        Ok(())
    }
}
