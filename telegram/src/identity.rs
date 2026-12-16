use std::rc::Rc;

use split_core::{Group, GroupId, GroupRepository, Member, MemberId, MemberRepository, PlatformDirectory, now_utc};

use crate::BotResult;

pub const PLATFORM: &str = "telegram";
pub const DEFAULT_CURRENCY: &str = "USD";

pub trait IdentityResolving {
    fn resolve_member(&self, external_user_id: &str, username: Option<&str>, display_name: &str)
    -> BotResult<MemberId>;
    fn resolve_group(&self, external_chat_id: &str) -> BotResult<GroupId>;
    fn ensure_group_membership(&self, group_id: &GroupId, member_id: &MemberId) -> BotResult<()>;
}

pub struct IdentityResolver {
    platform_directory: Rc<dyn PlatformDirectory>,
    member_repository: Rc<dyn MemberRepository>,
    group_repository: Rc<dyn GroupRepository>,
}

impl IdentityResolver {
    pub fn new(
        platform_directory: Rc<dyn PlatformDirectory>,
        member_repository: Rc<dyn MemberRepository>,
        group_repository: Rc<dyn GroupRepository>,
    ) -> Self {
        Self {
            platform_directory,
            member_repository,
            group_repository,
        }
    }
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl IdentityResolving for IdentityResolver {
    fn resolve_member(
        &self,
        external_user_id: &str,
        username: Option<&str>,
        display_name: &str,
    ) -> BotResult<MemberId> {
        let member_id = match self.platform_directory.find_member(PLATFORM, external_user_id)? {
            Some(existing) => existing,
            None => {
                let new_id = MemberId::new(new_id());
                self.member_repository.create(&Member {
                    id: new_id.clone(),
                    display_name: display_name.to_string(),
                })?;
                self.platform_directory
                    .link_member(PLATFORM, external_user_id, &new_id)?;
                new_id
            }
        };
        if let Some(username) = username {
            self.platform_directory
                .set_username(PLATFORM, external_user_id, username)?;
        }
        Ok(member_id)
    }

    fn resolve_group(&self, external_chat_id: &str) -> BotResult<GroupId> {
        if let Some(existing) = self.platform_directory.find_group(PLATFORM, external_chat_id)? {
            return Ok(existing);
        }
        let new_id = GroupId::new(new_id());
        self.group_repository.create(&Group {
            id: new_id.clone(),
            default_currency: DEFAULT_CURRENCY.to_string(),
            created_at: now_utc(),
        })?;
        self.platform_directory
            .link_group(PLATFORM, external_chat_id, &new_id)?;
        Ok(new_id)
    }

    fn ensure_group_membership(&self, group_id: &GroupId, member_id: &MemberId) -> BotResult<()> {
        let members = self.member_repository.find_by_group(group_id)?;
        if !members.iter().any(|it| it.id == *member_id) {
            self.group_repository.add_member(group_id, member_id)?;
        }
        Ok(())
    }
}
