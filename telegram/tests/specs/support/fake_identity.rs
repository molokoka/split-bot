use std::cell::RefCell;

use split_core::{GroupId, MemberId};
use split_telegram::BotResult;
use split_telegram::identity::IdentityResolving;

// Hands back ids equal to the external ones, and records every resolution it was asked for.
#[derive(Default)]
pub struct FakeIdentityResolver {
    pub resolved_member_ids: RefCell<Vec<String>>,
    pub resolved_group_ids: RefCell<Vec<String>>,
    pub group_memberships: RefCell<Vec<(GroupId, MemberId)>>,
}

impl IdentityResolving for FakeIdentityResolver {
    fn resolve_member(
        &self,
        external_user_id: &str,
        _username: Option<&str>,
        _display_name: &str,
    ) -> BotResult<MemberId> {
        self.resolved_member_ids.borrow_mut().push(external_user_id.to_string());
        Ok(MemberId::new(external_user_id))
    }

    fn resolve_group(&self, external_chat_id: &str) -> BotResult<GroupId> {
        self.resolved_group_ids.borrow_mut().push(external_chat_id.to_string());
        Ok(GroupId::new(external_chat_id))
    }

    fn ensure_group_membership(&self, group_id: &GroupId, member_id: &MemberId) -> BotResult<()> {
        self.group_memberships
            .borrow_mut()
            .push((group_id.clone(), member_id.clone()));
        Ok(())
    }
}
