use indexmap::IndexMap;
use time::OffsetDateTime;

use crate::{Expense, ExpenseId, Group, GroupId, Member, MemberId, Settlement, SettlementId};

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct RepositoryError(#[from] pub BoxError);

pub type RepositoryResult<T> = Result<T, RepositoryError>;

pub trait MemberRepository {
    fn create(&self, member: &Member) -> RepositoryResult<()>;
    fn find(&self, id: &MemberId) -> RepositoryResult<Option<Member>>;
    fn find_by_group(&self, group_id: &GroupId) -> RepositoryResult<Vec<Member>>;
}

pub trait GroupRepository {
    fn create(&self, group: &Group) -> RepositoryResult<()>;
    fn find(&self, id: &GroupId) -> RepositoryResult<Option<Group>>;
    fn add_member(&self, group_id: &GroupId, member_id: &MemberId) -> RepositoryResult<()>;
    fn update_currency(&self, id: &GroupId, currency: &str) -> RepositoryResult<()>;
}

pub trait ExpenseRepository {
    fn create(&self, expense: &Expense) -> RepositoryResult<()>;
    fn find(&self, id: &ExpenseId) -> RepositoryResult<Option<Expense>>;
    fn list_active(&self, group_id: &GroupId) -> RepositoryResult<Vec<Expense>>;
    fn soft_delete(&self, id: &ExpenseId, deleted_at: OffsetDateTime) -> RepositoryResult<()>;
}

pub trait SettlementRepository {
    fn create(&self, settlement: &Settlement) -> RepositoryResult<()>;
    fn list_active(&self, group_id: &GroupId) -> RepositoryResult<Vec<Settlement>>;
    fn soft_delete(&self, id: &SettlementId, deleted_at: OffsetDateTime) -> RepositoryResult<()>;
}

pub trait PlatformDirectory {
    fn find_member(&self, platform: &str, external_user_id: &str) -> RepositoryResult<Option<MemberId>>;
    fn link_member(&self, platform: &str, external_user_id: &str, member_id: &MemberId) -> RepositoryResult<()>;
    fn find_member_by_username(&self, platform: &str, username: &str) -> RepositoryResult<Option<MemberId>>;
    fn set_username(&self, platform: &str, external_user_id: &str, username: &str) -> RepositoryResult<()>;
    fn find_group(&self, platform: &str, external_chat_id: &str) -> RepositoryResult<Option<GroupId>>;
    fn link_group(&self, platform: &str, external_chat_id: &str, group_id: &GroupId) -> RepositoryResult<()>;
    // A member with no linked identity, or no username set, is absent; callers fall back to the display name.
    fn find_usernames(&self, platform: &str, member_ids: &[MemberId]) -> RepositoryResult<IndexMap<MemberId, String>>;
}
