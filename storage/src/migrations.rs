use std::time::Instant;

use rusqlite::{Connection, OptionalExtension, params};

use crate::StorageError;

pub struct Migration {
    pub version: &'static str,
    pub description: &'static str,
    pub script: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: [Migration; 5] = [
    Migration {
        version: "1",
        description: "init",
        script: "V1__init.sql",
        sql: include_str!("../migrations/V1__init.sql"),
    },
    Migration {
        version: "2",
        description: "add platform identity username",
        script: "V2__add_platform_identity_username.sql",
        sql: include_str!("../migrations/V2__add_platform_identity_username.sql"),
    },
    Migration {
        version: "3",
        description: "add split flow state",
        script: "V3__add_split_flow_state.sql",
        sql: include_str!("../migrations/V3__add_split_flow_state.sql"),
    },
    Migration {
        version: "4",
        description: "add vocabulary graph",
        script: "V4__add_vocabulary_graph.sql",
        sql: include_str!("../migrations/V4__add_vocabulary_graph.sql"),
    },
    Migration {
        version: "5",
        description: "add digest and daily run",
        script: "V5__add_digest_and_daily_run.sql",
        sql: include_str!("../migrations/V5__add_digest_and_daily_run.sql"),
    },
];

// The DDL Flyway issues for SQLite, so a rollback to the Kotlin image finds the history it expects.
const HISTORY_TABLE_DDL: &str = r#"CREATE TABLE IF NOT EXISTS "main"."flyway_schema_history" (
    "installed_rank" INT NOT NULL PRIMARY KEY,
    "version" VARCHAR(50),
    "description" VARCHAR(200) NOT NULL,
    "type" VARCHAR(20) NOT NULL,
    "script" VARCHAR(1000) NOT NULL,
    "checksum" INT,
    "installed_by" VARCHAR(100) NOT NULL,
    "installed_on" TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%f','now')),
    "execution_time" INT NOT NULL,
    "success" BOOLEAN NOT NULL
);
CREATE INDEX "main"."flyway_schema_history_s_idx" ON "flyway_schema_history" ("success");"#;

// Flyway's checksum: CRC32 over the script's lines, line breaks and a leading BOM removed.
pub fn flyway_checksum(sql: &str) -> i32 {
    let text = sql.strip_prefix('\u{feff}').unwrap_or(sql);
    let mut crc = Crc32::new();
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(['\n', '\r']).unwrap_or(rest.len());
        crc.update(&rest.as_bytes()[..end]);
        rest = &rest[end..];
        rest = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix(['\r', '\n']))
            .unwrap_or(rest);
    }
    crc.finish() as i32
}

struct Crc32(u32);

impl Crc32 {
    fn new() -> Self {
        Crc32(0xFFFF_FFFF)
    }

    fn update(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u32::from(*byte);
            for _ in 0..8 {
                let mask = (self.0 & 1).wrapping_neg();
                self.0 = (self.0 >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
    }

    fn finish(&self) -> u32 {
        !self.0
    }
}

struct Applied {
    version: Option<String>,
    checksum: Option<i32>,
    success: bool,
}

pub fn migrate(db: &Connection, migrations: &[Migration]) -> Result<(), StorageError> {
    let tx = db.unchecked_transaction()?;
    let has_history: Option<String> = tx
        .query_row(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'flyway_schema_history'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if has_history.is_none() {
        tx.execute_batch(HISTORY_TABLE_DDL)?;
    }

    let applied: Vec<Applied> = tx
        .prepare("SELECT version, checksum, success FROM flyway_schema_history ORDER BY installed_rank")?
        .query_map([], |r| {
            Ok(Applied {
                version: r.get(0)?,
                checksum: r.get(1)?,
                success: r.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    if let Some(failed) = applied.iter().find(|it| !it.success) {
        return Err(StorageError::Migration(format!(
            "failed migration version {} found in flyway_schema_history",
            failed.version.as_deref().unwrap_or("?")
        )));
    }
    for migration in migrations {
        let recorded = applied
            .iter()
            .find(|it| it.version.as_deref() == Some(migration.version));
        if let Some(recorded) = recorded
            && recorded.checksum != Some(flyway_checksum(migration.sql))
        {
            return Err(StorageError::Migration(format!(
                "checksum mismatch for migration version {}: applied {:?}, resolved locally {}",
                migration.version,
                recorded.checksum,
                flyway_checksum(migration.sql)
            )));
        }
    }

    let mut next_rank: i64 = tx.query_row(
        "SELECT COALESCE(MAX(installed_rank), 0) + 1 FROM flyway_schema_history",
        [],
        |r| r.get(0),
    )?;
    for migration in migrations {
        if applied
            .iter()
            .any(|it| it.version.as_deref() == Some(migration.version))
        {
            continue;
        }
        let started = Instant::now();
        tx.execute_batch(migration.sql)?;
        let execution_time = started.elapsed().as_millis() as i64;
        tx.execute(
            r#"INSERT INTO "main"."flyway_schema_history" ("installed_rank", "version", "description", "type", "script", "checksum", "installed_by", "execution_time", "success") VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
            params![
                next_rank,
                migration.version,
                migration.description,
                "SQL",
                migration.script,
                flyway_checksum(migration.sql),
                "",
                execution_time,
                true
            ],
        )?;
        next_rank += 1;
    }
    tx.commit()?;
    Ok(())
}
