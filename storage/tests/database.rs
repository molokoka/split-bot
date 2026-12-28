mod common;

use std::path::Path;

use common::*;
use indexmap::IndexMap;
use rusqlite::Connection;
use split_core::{ExpenseRepository, GroupId, MemberId, MemberRepository, SettlementRepository};
use split_storage::{
    MIGRATIONS, SplitFlowStateRepository, SplitFlowStateRow, SplitFlowStateType, SqliteExpenseRepository,
    SqliteMemberRepository, SqliteSettlementRepository, SqliteSplitFlowStateRepository, connect_database,
    flyway_checksum, migrate,
};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/kotlin-v3.db");

fn copy_of_fixture(dir: &Path) -> String {
    let path = dir.join("split.db");
    std::fs::copy(FIXTURE, &path).unwrap();
    path.to_str().unwrap().to_string()
}

// installed_rank, version, description, type, script, checksum, installed_by, success
type HistoryRow = (i64, String, String, String, String, i64, String, i64);

fn history(db: &Connection) -> Vec<HistoryRow> {
    let mut statement = db
        .prepare(
            "SELECT installed_rank, version, description, type, script, checksum, installed_by, success \
             FROM flyway_schema_history ORDER BY installed_rank",
        )
        .unwrap();
    statement
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn schema_sql(db: &Connection, name: &str) -> Option<String> {
    db.query_row("SELECT sql FROM sqlite_master WHERE name = ?", [name], |r| r.get(0))
        .ok()
}

#[test]
fn migrates_a_fresh_database_file_and_applies_wal_foreign_key_busy_timeout_pragmas() {
    let t = test_database();
    let mut statement =
        t.db.prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' \
             AND name != 'flyway_schema_history'",
        )
        .unwrap();
    let mut tables: Vec<String> = statement
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    tables.sort();

    assert_eq!(
        tables,
        vec![
            "card",
            "concept",
            "daily_run",
            "digest_entry",
            "edge",
            "expense",
            "expense_share",
            "group_",
            "group_member",
            "member",
            "platform_group_link",
            "platform_identity",
            "review",
            "settlement",
            "sighting",
            "split_flow_state"
        ]
    );
    let pragma = |name: &str| -> String {
        t.db.query_row(&format!("PRAGMA {name}"), [], |r| r.get::<_, rusqlite::types::Value>(0))
            .map(|v| match v {
                rusqlite::types::Value::Integer(i) => i.to_string(),
                rusqlite::types::Value::Text(s) => s,
                other => format!("{other:?}"),
            })
            .unwrap()
    };
    assert_eq!(pragma("journal_mode"), "wal");
    assert_eq!(pragma("foreign_keys"), "1");
    assert_eq!(pragma("synchronous"), "1");
    assert_eq!(pragma("busy_timeout"), "5000");
}

#[test]
fn computes_the_checksums_flyway_recorded_for_v1_to_v3() {
    let kotlin = Connection::open(FIXTURE).unwrap();
    let recorded: Vec<i64> = history(&kotlin).into_iter().map(|row| row.5).collect();

    let computed: Vec<i64> = MIGRATIONS[..3]
        .iter()
        .map(|m| i64::from(flyway_checksum(m.sql)))
        .collect();

    assert_eq!(computed, recorded);
}

#[test]
fn checksums_lines_the_way_flyway_reads_them() {
    assert_eq!(flyway_checksum("a\nb"), flyway_checksum("a\r\nb\n"));
    assert_eq!(flyway_checksum("\u{feff}a\rb"), flyway_checksum("ab"));
    assert_ne!(flyway_checksum("ab"), flyway_checksum("a b"));
}

#[test]
fn records_a_fresh_database_exactly_as_flyway_would() {
    let kotlin = Connection::open(FIXTURE).unwrap();
    let t = test_database();

    assert_eq!(history(&t.db)[..3], history(&kotlin));
    assert_eq!(
        schema_sql(&t.db, "flyway_schema_history"),
        schema_sql(&kotlin, "flyway_schema_history")
    );
    assert_eq!(
        schema_sql(&t.db, "flyway_schema_history_s_idx"),
        schema_sql(&kotlin, "flyway_schema_history_s_idx")
    );
    let installed_on: String =
        t.db.query_row(
            "SELECT installed_on FROM flyway_schema_history WHERE installed_rank = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(installed_on.len(), "2026-12-15 11:37:26.536".len());
}

#[test]
fn creates_the_same_schema_the_kotlin_bot_did() {
    let kotlin = Connection::open(FIXTURE).unwrap();
    let db = Connection::open_in_memory().unwrap();
    migrate(&db, &MIGRATIONS[..3]).unwrap();
    let schema = |db: &Connection| -> Vec<(String, Option<String>)> {
        let mut statement = db.prepare("SELECT name, sql FROM sqlite_master ORDER BY name").unwrap();
        statement
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };

    assert_eq!(schema(&db), schema(&kotlin));
}

#[test]
fn adds_the_vocabulary_graph_to_the_kotlin_database_without_touching_its_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = copy_of_fixture(dir.path());
    let before = history(&Connection::open(&path).unwrap());

    let db = connect_database(&path).unwrap();

    let after = history(&db);
    assert_eq!(after[..3], before);
    assert_eq!(after[3].4, "V4__add_vocabulary_graph.sql");
    assert_eq!(after.len(), MIGRATIONS.len());
}

#[test]
fn the_vocabulary_survives_the_digest_migration() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("split.db");
    let old = Connection::open(&path).unwrap();
    migrate(&old, &MIGRATIONS[..4]).unwrap();
    old.execute_batch(
        "INSERT INTO concept VALUES ('npm-ci', 'npm ci', 'Installs.', 'In CI.', 2, 'kept', '2026-12-26');
         INSERT INTO sighting VALUES ('npm-ci', 's1', '/split', '2026-12-26', 'asked', 3);",
    )
    .unwrap();
    let vocabulary = |db: &Connection| -> (String, String, i64) {
        db.query_row(
            "SELECT term, status, usage FROM concept INNER JOIN concept_rank ON concept = slug",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
    };
    let before = vocabulary(&old);
    drop(old);

    let db = connect_database(path.to_str().unwrap()).unwrap();

    assert_eq!(vocabulary(&db), before);
    assert_eq!(history(&db)[4].4, "V5__add_digest_and_daily_run.sql");
    db.execute("INSERT INTO digest_entry VALUES ('2026-12-28', 1, 'npm-ci', 0)", [])
        .unwrap();
    db.execute("INSERT INTO daily_run VALUES ('digest', '2026-12-28')", [])
        .unwrap();
    let refused = [
        "INSERT INTO digest_entry VALUES ('2026-12-28', 1, 'npm-ci', 0)",
        "INSERT INTO digest_entry VALUES ('2026-12-28', 2, 'missing', 0)",
        "INSERT INTO digest_entry VALUES ('2026-12-28', 2, 'npm-ci', 2)",
        "INSERT INTO daily_run VALUES ('digest', '2026-12-28')",
    ]
    .map(|sql| db.execute(sql, []).is_err());
    assert_eq!(refused, [true; 4]);
}

#[test]
fn reads_the_rows_the_kotlin_bot_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let db = connect_database(&copy_of_fixture(dir.path())).unwrap();
    let group = GroupId::new("1e1df0ae-f529-422e-a7bd-507a4304e57a");

    let names: Vec<String> = SqliteMemberRepository::new(db.clone())
        .find_by_group(&group)
        .unwrap()
        .into_iter()
        .map(|it| it.display_name)
        .collect();
    let expenses = SqliteExpenseRepository::new(db.clone()).list_active(&group).unwrap();
    let settlements = SqliteSettlementRepository::new(db.clone()).list_active(&group).unwrap();

    assert_eq!(names, vec!["Carol", "Alice", "Bobby"]);
    let summary: Vec<(String, i64, String)> = expenses
        .iter()
        .map(|it| {
            (
                it.description.clone(),
                it.amount,
                split_core::instant_to_string(it.created_at),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("dinner".to_string(), 9000, "2026-12-12T11:37:26.743020Z".to_string()),
            ("lunch".to_string(), 3000, "2026-12-13T11:37:26.753936Z".to_string()),
            ("taxi".to_string(), 2400, "2026-12-14T11:37:26.758027Z".to_string()),
        ]
    );
    assert_eq!(
        split_core::instant_to_string(settlements[0].created_at),
        "2026-12-14T12:00:00.120Z"
    );
}

#[test]
fn reads_split_flow_rows_left_mid_flow_by_the_kotlin_bot_and_writes_them_back_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let db = connect_database(&copy_of_fixture(dir.path())).unwrap();
    let repo = SqliteSplitFlowStateRepository::new(db.clone());
    let group = GroupId::new("1e1df0ae-f529-422e-a7bd-507a4304e57a");
    let alice = MemberId::new("98b56085-c0c4-46c5-a07c-e41763520150");
    let bobby = MemberId::new("b340c973-ddac-4bb6-ba91-7f2ee579ac4c");
    let carol = MemberId::new("03228c68-54dd-4124-9bbe-d3d8cd7cf659");
    let raw = |db: &Connection| -> Vec<Vec<rusqlite::types::Value>> {
        let mut statement = db
            .prepare("SELECT * FROM split_flow_state ORDER BY prompt_message_id")
            .unwrap();
        statement
            .query_map([], |r| (0..19).map(|i| r.get(i)).collect())
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    let before = raw(&db);

    let rows = repo.list_by_chat(-1001).unwrap();

    assert_eq!(
        rows[0],
        SplitFlowStateRow {
            description: Some("dinner \"&\" <b>".into()),
            amount: Some(9000),
            currency: Some("USD".into()),
            stage: Some("ENTERING_AMOUNTS".into()),
            participant_ids: Some(vec![alice.clone(), carol.clone(), bobby.clone()]),
            amounts_entered: Some(IndexMap::from([(carol.clone(), 1250), (alice.clone(), 4000)])),
            actions_message_id: Some(11),
            pending_participant_id: Some(bobby.clone()),
            pending_prompt_message_id: Some(12),
            pending_is_auto_advance: Some(false),
            ..SplitFlowStateRow::new(-1001, group.clone(), SplitFlowStateType::Split, alice.clone(), 10)
        }
    );
    assert_eq!(
        rows[2],
        SplitFlowStateRow {
            description: Some("café ☕".into()),
            amount: Some(9000),
            currency: Some("USD".into()),
            awaiting: Some("PARTICIPANTS".into()),
            split_type_hint: Some("EXACT".into()),
            mention_usernames: Some(vec!["alice".into(), "bobby".into()]),
            exact_amounts: Some(vec![5000, 4025]),
            ..SplitFlowStateRow::new(-1001, group, SplitFlowStateType::Draft, carol, 30)
        }
    );
    for row in &rows {
        repo.upsert(row).unwrap();
    }
    assert_eq!(raw(&db), before);
}

#[test]
fn applies_only_the_migrations_a_database_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("split.db");
    let db = Connection::open(&path).unwrap();
    migrate(&db, &MIGRATIONS[..2]).unwrap();
    db.execute("INSERT INTO member (id, display_name) VALUES ('m1', 'Kept')", [])
        .unwrap();

    migrate(&db, &MIGRATIONS).unwrap();

    let versions: Vec<(i64, String)> = history(&db).into_iter().map(|row| (row.0, row.1)).collect();
    assert_eq!(
        versions,
        vec![
            (1, "1".into()),
            (2, "2".into()),
            (3, "3".into()),
            (4, "4".into()),
            (5, "5".into())
        ]
    );
    assert!(schema_sql(&db, "split_flow_state").is_some());
    let kept: String = db
        .query_row("SELECT display_name FROM member", [], |r| r.get(0))
        .unwrap();
    assert_eq!(kept, "Kept");
}

#[test]
fn refuses_a_database_whose_recorded_checksum_differs() {
    let dir = tempfile::tempdir().unwrap();
    let path = copy_of_fixture(dir.path());
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE flyway_schema_history SET checksum = 1 WHERE version = '2'", [])
        .unwrap();

    let error = connect_database(&path).unwrap_err();

    assert!(
        error.to_string().contains("checksum mismatch for migration version 2"),
        "{error}"
    );
}

#[test]
fn a_failed_migration_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let db = Connection::open(dir.path().join("split.db")).unwrap();
    migrate(&db, &MIGRATIONS[..1]).unwrap();
    db.execute_batch("CREATE TABLE split_flow_state (x INTEGER)").unwrap();

    assert!(migrate(&db, &MIGRATIONS).is_err());

    let versions: Vec<String> = history(&db).into_iter().map(|row| row.1).collect();
    assert_eq!(versions, vec!["1"]);
    assert!(schema_sql(&db, "idx_platform_identity_username").is_none());
}
