use std::path::Path;

use rusqlite::Connection;

use crate::error::{ApiError, ApiResult};

const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/0001_init.sql")),
    (2, include_str!("../migrations/0002_phase2.sql")),
    (3, include_str!("../migrations/0003_phase3.sql")),
    (4, include_str!("../migrations/0004_phase4.sql")),
    (5, include_str!("../migrations/0005_phase5.sql")),
    (6, include_str!("../migrations/0006_phase6.sql")),
    (7, include_str!("../migrations/0007_phase7.sql")),
];

pub fn open_database(path: &Path) -> ApiResult<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut connection = Connection::open(path)?;
    connection.execute_batch("PRAGMA foreign_keys = ON;")?;
    apply_migrations(&mut connection)?;
    crate::seed::seed_defaults(&connection)?;

    Ok(connection)
}

pub fn schema_version(connection: &Connection) -> ApiResult<i64> {
    Ok(connection.query_row("PRAGMA user_version", [], |row| row.get(0))?)
}

pub fn apply_migrations(connection: &mut Connection) -> ApiResult<()> {
    let current = schema_version(connection)?;
    let latest = MIGRATIONS
        .iter()
        .map(|(version, _)| *version)
        .max()
        .unwrap_or(0);

    if current > latest {
        return Err(ApiError::internal(format!(
            "Database schema version {current} is newer than supported version {latest}"
        )));
    }

    for (version, sql) in MIGRATIONS {
        if *version <= current {
            continue;
        }

        let transaction = connection.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", version)?;
        transaction.commit()?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn applies_initial_migration_and_is_idempotent() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let mut connection = open_database(&db_path).unwrap();
        assert_eq!(schema_version(&connection).unwrap(), 7);

        let table_count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name IN ('projects','episodes','scenes','lines','characters','locations','storyboard_shots','soundtracks','style_presets','platform_presets','subtitle_styles','animation_presets','voice_profiles','provider_configs','assets','jobs','job_logs','settings','pronunciation_rules','accounts')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(table_count, 20);

        let providers: i64 = connection
            .query_row("SELECT count(*) FROM provider_configs", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert!(providers >= 2);

        apply_migrations(&mut connection).unwrap();
        assert_eq!(schema_version(&connection).unwrap(), 7);
    }

    #[test]
    fn reopens_persisted_database() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("persist.db");
        {
            let connection = open_database(&db_path).unwrap();
            connection
                .execute(
                    "INSERT INTO settings (key, value, updated_at) VALUES ('probe', 'ok', '2026-01-01T00:00:00Z')",
                    [],
                )
                .unwrap();
        }

        let reopened = open_database(&db_path).unwrap();
        let value: String = reopened
            .query_row(
                "SELECT value FROM settings WHERE key = 'probe'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(value, "ok");
    }
}
