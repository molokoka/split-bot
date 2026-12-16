use std::rc::Rc;

use indexmap::IndexMap;
use rusqlite::{Connection, Row, params, params_from_iter};
use split_core::{
    Expense, ExpenseId, ExpenseRepository, ExpenseShare, Group, GroupId, GroupRepository, Member, MemberId,
    MemberRepository, PlatformDirectory, RepositoryError, RepositoryResult, Settlement, SettlementId,
    SettlementRepository, SplitType, instant_to_string, parse_instant,
};
use time::OffsetDateTime;

pub(crate) fn repo_error(error: impl std::error::Error + Send + Sync + 'static) -> RepositoryError {
    RepositoryError(Box::new(error))
}

pub(crate) trait OrRepositoryError<T> {
    fn repo(self) -> RepositoryResult<T>;
}

impl<T, E: std::error::Error + Send + Sync + 'static> OrRepositoryError<T> for Result<T, E> {
    fn repo(self) -> RepositoryResult<T> {
        self.map_err(repo_error)
    }
}

fn instant(text: &str) -> rusqlite::Result<OffsetDateTime> {
    parse_instant(text)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))
}

fn optional_instant(text: Option<String>) -> rusqlite::Result<Option<OffsetDateTime>> {
    text.map(|it| instant(&it)).transpose()
}

// Exposed's singleOrNull: two matching rows count as no match.
pub(crate) fn single_or_none<T>(rows: Vec<T>) -> Option<T> {
    if rows.len() == 1 { rows.into_iter().next() } else { None }
}

pub(crate) fn collect<T>(
    db: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
    map: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> RepositoryResult<Vec<T>> {
    let mut statement = db.prepare_cached(sql).repo()?;
    statement
        .query_map(params, map)
        .repo()?
        .collect::<Result<Vec<_>, _>>()
        .repo()
}

pub struct SqliteMemberRepository {
    db: Rc<Connection>,
}

impl SqliteMemberRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

fn to_member(row: &Row) -> rusqlite::Result<Member> {
    Ok(Member {
        id: MemberId::new(row.get::<_, String>(0)?),
        display_name: row.get(1)?,
    })
}

impl MemberRepository for SqliteMemberRepository {
    fn create(&self, member: &Member) -> RepositoryResult<()> {
        self.db
            .execute(
                r#"INSERT INTO "member" (id, display_name) VALUES (?, ?)"#,
                params![member.id.value(), member.display_name],
            )
            .repo()?;
        Ok(())
    }

    fn find(&self, id: &MemberId) -> RepositoryResult<Option<Member>> {
        let rows = collect(
            &self.db,
            r#"SELECT "member".id, "member".display_name FROM "member" WHERE "member".id = ?"#,
            [id.value()],
            to_member,
        )?;
        Ok(single_or_none(rows))
    }

    fn find_by_group(&self, group_id: &GroupId) -> RepositoryResult<Vec<Member>> {
        collect(
            &self.db,
            r#"SELECT "member".id, "member".display_name, group_member.group_id, group_member.member_id FROM "member" INNER JOIN group_member ON "member".id = group_member.member_id WHERE group_member.group_id = ?"#,
            [group_id.value()],
            to_member,
        )
    }
}

pub struct SqliteGroupRepository {
    db: Rc<Connection>,
}

impl SqliteGroupRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

impl GroupRepository for SqliteGroupRepository {
    fn create(&self, group: &Group) -> RepositoryResult<()> {
        self.db
            .execute(
                "INSERT INTO group_ (id, default_currency, created_at) VALUES (?, ?, ?)",
                params![
                    group.id.value(),
                    group.default_currency,
                    instant_to_string(group.created_at)
                ],
            )
            .repo()?;
        Ok(())
    }

    fn find(&self, id: &GroupId) -> RepositoryResult<Option<Group>> {
        let rows = collect(
            &self.db,
            "SELECT group_.id, group_.default_currency, group_.created_at FROM group_ WHERE group_.id = ?",
            [id.value()],
            |row| {
                Ok(Group {
                    id: GroupId::new(row.get::<_, String>(0)?),
                    default_currency: row.get(1)?,
                    created_at: instant(&row.get::<_, String>(2)?)?,
                })
            },
        )?;
        Ok(single_or_none(rows))
    }

    fn add_member(&self, group_id: &GroupId, member_id: &MemberId) -> RepositoryResult<()> {
        self.db
            .execute(
                "INSERT INTO group_member (group_id, member_id) VALUES (?, ?)",
                params![group_id.value(), member_id.value()],
            )
            .repo()?;
        Ok(())
    }

    fn update_currency(&self, id: &GroupId, currency: &str) -> RepositoryResult<()> {
        self.db
            .execute(
                "UPDATE group_ SET default_currency=? WHERE group_.id = ?",
                params![currency, id.value()],
            )
            .repo()?;
        Ok(())
    }
}

pub struct SqliteExpenseRepository {
    db: Rc<Connection>,
}

impl SqliteExpenseRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }

    fn shares_for(&self, id: &str) -> RepositoryResult<Vec<ExpenseShare>> {
        collect(
            &self.db,
            "SELECT expense_share.expense_id, expense_share.member_id, expense_share.share_amount_cents FROM expense_share WHERE expense_share.expense_id = ? ORDER BY expense_share.member_id ASC",
            [id],
            |row| {
                Ok(ExpenseShare {
                    member_id: MemberId::new(row.get::<_, String>(1)?),
                    share_amount: row.get(2)?,
                })
            },
        )
    }

    fn with_shares(&self, rows: Vec<Expense>) -> RepositoryResult<Vec<Expense>> {
        rows.into_iter()
            .map(|expense| {
                Ok(Expense {
                    shares: self.shares_for(expense.id.value())?,
                    ..expense
                })
            })
            .collect()
    }
}

const EXPENSE_COLUMNS: &str = "expense.id, expense.group_id, expense.currency, expense.description, expense.amount_cents, expense.payer_id, expense.split_type, expense.created_by, expense.created_at, expense.deleted_at";

fn to_expense(row: &Row) -> rusqlite::Result<Expense> {
    let split_type: String = row.get(6)?;
    Ok(Expense {
        id: ExpenseId::new(row.get::<_, String>(0)?),
        group_id: GroupId::new(row.get::<_, String>(1)?),
        currency: row.get(2)?,
        description: row.get(3)?,
        amount: row.get(4)?,
        payer_id: MemberId::new(row.get::<_, String>(5)?),
        split_type: SplitType::from_name(&split_type).ok_or_else(|| {
            rusqlite::Error::FromSqlConversionFailure(
                6,
                rusqlite::types::Type::Text,
                format!("unknown split type {split_type}").into(),
            )
        })?,
        created_by: MemberId::new(row.get::<_, String>(7)?),
        created_at: instant(&row.get::<_, String>(8)?)?,
        shares: Vec::new(),
        deleted_at: optional_instant(row.get(9)?)?,
    })
}

impl ExpenseRepository for SqliteExpenseRepository {
    fn create(&self, expense: &Expense) -> RepositoryResult<()> {
        let tx = self.db.unchecked_transaction().repo()?;
        tx.execute(
            "INSERT INTO expense (id, group_id, currency, description, amount_cents, payer_id, split_type, created_by, created_at, deleted_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                expense.id.value(),
                expense.group_id.value(),
                expense.currency,
                expense.description,
                expense.amount,
                expense.payer_id.value(),
                expense.split_type.name(),
                expense.created_by.value(),
                instant_to_string(expense.created_at),
                expense.deleted_at.map(instant_to_string),
            ],
        )
        .repo()?;
        for share in &expense.shares {
            tx.execute(
                "INSERT INTO expense_share (expense_id, member_id, share_amount_cents) VALUES (?, ?, ?)",
                params![expense.id.value(), share.member_id.value(), share.share_amount],
            )
            .repo()?;
        }
        tx.commit().repo()
    }

    fn find(&self, id: &ExpenseId) -> RepositoryResult<Option<Expense>> {
        let rows = collect(
            &self.db,
            &format!("SELECT {EXPENSE_COLUMNS} FROM expense WHERE expense.id = ?"),
            [id.value()],
            to_expense,
        )?;
        Ok(single_or_none(self.with_shares(rows)?))
    }

    fn list_active(&self, group_id: &GroupId) -> RepositoryResult<Vec<Expense>> {
        let rows = collect(
            &self.db,
            &format!(
                "SELECT {EXPENSE_COLUMNS} FROM expense WHERE (expense.group_id = ?) AND (expense.deleted_at IS NULL)"
            ),
            [group_id.value()],
            to_expense,
        )?;
        self.with_shares(rows)
    }

    fn soft_delete(&self, id: &ExpenseId, deleted_at: OffsetDateTime) -> RepositoryResult<()> {
        self.db
            .execute(
                "UPDATE expense SET deleted_at=? WHERE expense.id = ?",
                params![instant_to_string(deleted_at), id.value()],
            )
            .repo()?;
        Ok(())
    }
}

pub struct SqliteSettlementRepository {
    db: Rc<Connection>,
}

impl SqliteSettlementRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

impl SettlementRepository for SqliteSettlementRepository {
    fn create(&self, settlement: &Settlement) -> RepositoryResult<()> {
        self.db
            .execute(
                "INSERT INTO settlement (id, group_id, currency, from_member_id, to_member_id, amount_cents, created_by, created_at, deleted_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    settlement.id.value(),
                    settlement.group_id.value(),
                    settlement.currency,
                    settlement.from_member_id.value(),
                    settlement.to_member_id.value(),
                    settlement.amount,
                    settlement.created_by.value(),
                    instant_to_string(settlement.created_at),
                    settlement.deleted_at.map(instant_to_string),
                ],
            )
            .repo()?;
        Ok(())
    }

    fn list_active(&self, group_id: &GroupId) -> RepositoryResult<Vec<Settlement>> {
        collect(
            &self.db,
            "SELECT settlement.id, settlement.group_id, settlement.currency, settlement.from_member_id, settlement.to_member_id, settlement.amount_cents, settlement.created_by, settlement.created_at, settlement.deleted_at FROM settlement WHERE (settlement.group_id = ?) AND (settlement.deleted_at IS NULL)",
            [group_id.value()],
            |row| {
                Ok(Settlement {
                    id: SettlementId::new(row.get::<_, String>(0)?),
                    group_id: GroupId::new(row.get::<_, String>(1)?),
                    currency: row.get(2)?,
                    from_member_id: MemberId::new(row.get::<_, String>(3)?),
                    to_member_id: MemberId::new(row.get::<_, String>(4)?),
                    amount: row.get(5)?,
                    created_by: MemberId::new(row.get::<_, String>(6)?),
                    created_at: instant(&row.get::<_, String>(7)?)?,
                    deleted_at: optional_instant(row.get(8)?)?,
                })
            },
        )
    }

    fn soft_delete(&self, id: &SettlementId, deleted_at: OffsetDateTime) -> RepositoryResult<()> {
        self.db
            .execute(
                "UPDATE settlement SET deleted_at=? WHERE settlement.id = ?",
                params![instant_to_string(deleted_at), id.value()],
            )
            .repo()?;
        Ok(())
    }
}

pub struct SqlitePlatformDirectory {
    db: Rc<Connection>,
}

impl SqlitePlatformDirectory {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

const IDENTITY_COLUMNS: &str = "platform_identity.platform, platform_identity.external_user_id, platform_identity.member_id, platform_identity.username";

impl PlatformDirectory for SqlitePlatformDirectory {
    fn find_member(&self, platform: &str, external_user_id: &str) -> RepositoryResult<Option<MemberId>> {
        let rows = collect(
            &self.db,
            &format!(
                "SELECT {IDENTITY_COLUMNS} FROM platform_identity WHERE (platform_identity.platform = ?) AND (platform_identity.external_user_id = ?)"
            ),
            [platform, external_user_id],
            |row| Ok(MemberId::new(row.get::<_, String>(2)?)),
        )?;
        Ok(single_or_none(rows))
    }

    fn link_member(&self, platform: &str, external_user_id: &str, member_id: &MemberId) -> RepositoryResult<()> {
        self.db
            .execute(
                "INSERT INTO platform_identity (platform, external_user_id, member_id) VALUES (?, ?, ?)",
                params![platform, external_user_id, member_id.value()],
            )
            .repo()?;
        Ok(())
    }

    fn find_member_by_username(&self, platform: &str, username: &str) -> RepositoryResult<Option<MemberId>> {
        let rows = collect(
            &self.db,
            &format!(
                "SELECT {IDENTITY_COLUMNS} FROM platform_identity WHERE (platform_identity.platform = ?) AND (platform_identity.username = ?)"
            ),
            [platform, username],
            |row| Ok(MemberId::new(row.get::<_, String>(2)?)),
        )?;
        Ok(single_or_none(rows))
    }

    fn set_username(&self, platform: &str, external_user_id: &str, username: &str) -> RepositoryResult<()> {
        self.db
            .execute(
                "UPDATE platform_identity SET username=? WHERE (platform_identity.platform = ?) AND (platform_identity.external_user_id = ?)",
                params![username, platform, external_user_id],
            )
            .repo()?;
        Ok(())
    }

    fn find_group(&self, platform: &str, external_chat_id: &str) -> RepositoryResult<Option<GroupId>> {
        let rows = collect(
            &self.db,
            "SELECT platform_group_link.platform, platform_group_link.external_chat_id, platform_group_link.group_id FROM platform_group_link WHERE (platform_group_link.platform = ?) AND (platform_group_link.external_chat_id = ?)",
            [platform, external_chat_id],
            |row| Ok(GroupId::new(row.get::<_, String>(2)?)),
        )?;
        Ok(single_or_none(rows))
    }

    fn link_group(&self, platform: &str, external_chat_id: &str, group_id: &GroupId) -> RepositoryResult<()> {
        self.db
            .execute(
                "INSERT INTO platform_group_link (platform, external_chat_id, group_id) VALUES (?, ?, ?)",
                params![platform, external_chat_id, group_id.value()],
            )
            .repo()?;
        Ok(())
    }

    fn find_usernames(&self, platform: &str, member_ids: &[MemberId]) -> RepositoryResult<IndexMap<MemberId, String>> {
        if member_ids.is_empty() {
            return Ok(IndexMap::new());
        }
        let placeholders = vec!["?"; member_ids.len()].join(", ");
        let sql = format!(
            "SELECT {IDENTITY_COLUMNS} FROM platform_identity WHERE (platform_identity.platform = ?) AND (platform_identity.member_id IN ({placeholders}))"
        );
        let values = std::iter::once(platform).chain(member_ids.iter().map(MemberId::value));
        let rows = collect(&self.db, &sql, params_from_iter(values), |row| {
            Ok((
                MemberId::new(row.get::<_, String>(2)?),
                row.get::<_, Option<String>>(3)?,
            ))
        })?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, username)| username.map(|it| (id, it)))
            .collect())
    }
}
