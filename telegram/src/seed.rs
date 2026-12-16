// No split_flow_state scenarios: a seeded row would point at a Telegram message that doesn't exist.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use indexmap::IndexMap;
use split_core::{
    Cents, Expense, ExpenseId, ExpenseRepository, ExpenseShare, GroupId, MemberId, MemberRepository, SplitType,
    compute_balances, format_cents, now_utc, resolve_equal_split, resolve_exact_split, resolve_shares_split,
};

use crate::identity::{DEFAULT_CURRENCY, IdentityResolving, new_id};
use crate::text::kt_cmp;
use crate::{BotError, BotResult};

pub const SCENARIO_NAMES: [&str; 4] = ["members", "expenses", "unbalanced", "big-group"];

const SCENARIO_NAME_WIDTH: usize = 12;

fn description_of(name: &str) -> &'static str {
    match name {
        "members" => "Three members and nothing else — enough to drive /split by hand",
        "expenses" => "members, plus one expense of each split type across a few days",
        "unbalanced" => "Debts arranged in a chain, so /settle_suggest has something to simplify",
        _ => "Eight members, to see how the tables and keyboards hold up when lists get long",
    }
}

pub struct ScenarioContext {
    resolver: Rc<dyn IdentityResolving>,
    expense_repository: Rc<dyn ExpenseRepository>,
    pub group_id: GroupId,
    member_ids: RefCell<HashMap<String, MemberId>>,
}

fn cents(text: &str) -> Cents {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, "0"));
    whole.parse::<Cents>().expect("a scenario amount") * 100
        + format!("{fraction:0<2}").parse::<Cents>().expect("cents")
}

impl ScenarioContext {
    pub fn new(
        resolver: Rc<dyn IdentityResolving>,
        expense_repository: Rc<dyn ExpenseRepository>,
        group_id: GroupId,
    ) -> Self {
        Self {
            resolver,
            expense_repository,
            group_id,
            member_ids: RefCell::new(HashMap::new()),
        }
    }

    // Joins the group unless already in it; re-running a scenario leaves existing members alone.
    fn member(&self, username: &str) -> BotResult<MemberId> {
        let mut chars = username.chars();
        let display_name: String = chars
            .next()
            .map(|first| first.to_uppercase().chain(chars).collect())
            .unwrap_or_default();
        let member_id = self
            .resolver
            .resolve_member(&format!("test-{username}"), Some(username), &display_name)?;
        self.resolver.ensure_group_membership(&self.group_id, &member_id)?;
        self.member_ids
            .borrow_mut()
            .insert(username.to_string(), member_id.clone());
        Ok(member_id)
    }

    fn id(&self, username: &str) -> MemberId {
        self.member_ids.borrow()[username].clone()
    }

    fn members(&self, usernames: &[&str]) -> BotResult<()> {
        usernames.iter().try_for_each(|it| self.member(it).map(|_| ()))
    }

    fn equal_expense(
        &self,
        description: &str,
        amount: &str,
        paid_by: &str,
        days_ago: i64,
        between: &[&str],
    ) -> BotResult<()> {
        let total = cents(amount);
        let participants: Vec<MemberId> = between.iter().map(|it| self.id(it)).collect();
        let shares = resolve_equal_split(total, &self.id(paid_by), &participants);
        self.record(description, total, paid_by, days_ago, SplitType::Equal, shares)
    }

    fn exact_expense(
        &self,
        description: &str,
        amount: &str,
        paid_by: &str,
        days_ago: i64,
        amounts: &[(&str, &str)],
    ) -> BotResult<()> {
        let total = cents(amount);
        let by_member: IndexMap<MemberId, Cents> = amounts
            .iter()
            .map(|(name, share)| (self.id(name), cents(share)))
            .collect();
        let shares = resolve_exact_split(total, &by_member).map_err(|it| BotError::Invalid(it.to_string()))?;
        self.record(description, total, paid_by, days_ago, SplitType::Exact, shares)
    }

    fn shares_expense(
        &self,
        description: &str,
        amount: &str,
        paid_by: &str,
        days_ago: i64,
        shares: &[(&str, i64)],
    ) -> BotResult<()> {
        let total = cents(amount);
        let by_member: IndexMap<MemberId, i64> = shares.iter().map(|(name, count)| (self.id(name), *count)).collect();
        let shares = resolve_shares_split(total, &self.id(paid_by), &by_member);
        self.record(description, total, paid_by, days_ago, SplitType::Shares, shares)
    }

    fn record(
        &self,
        description: &str,
        amount: Cents,
        paid_by: &str,
        days_ago: i64,
        split_type: SplitType,
        shares: Vec<ExpenseShare>,
    ) -> BotResult<()> {
        let payer = self.id(paid_by);
        self.expense_repository.create(&Expense {
            id: ExpenseId::new(new_id()),
            group_id: self.group_id.clone(),
            currency: DEFAULT_CURRENCY.to_string(),
            description: description.to_string(),
            amount,
            payer_id: payer.clone(),
            split_type,
            created_by: payer,
            // Spread out, so /history and /expenses aren't all stamped the same instant.
            created_at: now_utc() - time::Duration::days(days_ago),
            shares,
            deleted_at: None,
        })?;
        Ok(())
    }
}

pub fn usage() -> String {
    let mut lines = vec![
        format!("Usage: seed <chatId> [scenario]   (default: {})", SCENARIO_NAMES[0]),
        "Scenarios:".to_string(),
    ];
    lines.extend(
        SCENARIO_NAMES
            .iter()
            .map(|name| format!("  {name:<width$} {}", description_of(name), width = SCENARIO_NAME_WIDTH)),
    );
    lines.join("\n")
}

pub fn apply_scenario(name: &str, context: &ScenarioContext) -> BotResult<()> {
    match name {
        "members" => context.members(&["alice", "bobby", "carol"]),
        "expenses" => {
            apply_scenario("members", context)?;
            context.exact_expense("dinner", "90.00", "alice", 3, &[("alice", "50.00"), ("bobby", "40.00")])?;
            context.equal_expense("lunch", "30.00", "bobby", 2, &["alice", "bobby", "carol"])?;
            context.shares_expense("taxi", "24.00", "carol", 1, &[("alice", 2), ("bobby", 1), ("carol", 1)])
        }
        "unbalanced" => {
            apply_scenario("members", context)?;
            // Each person covers the next, so nobody nets out and the naive settlement is a cycle.
            context.exact_expense("groceries", "60.00", "alice", 4, &[("bobby", "60.00")])?;
            context.exact_expense("cinema", "45.00", "bobby", 3, &[("carol", "45.00")])?;
            context.exact_expense("brunch", "33.00", "carol", 2, &[("alice", "33.00")])
        }
        "big-group" => context.members(&["alice", "bobby", "carol", "dave", "erin", "frank", "grace", "heidi"]),
        other => Err(BotError::Invalid(format!("Unknown scenario \"{other}\"."))),
    }
}

// What a scenario produced: the group's members, its expenses, and each member's net balance.
pub fn report(context: &ScenarioContext, member_repository: &dyn MemberRepository) -> BotResult<String> {
    let members = member_repository.find_by_group(&context.group_id)?;
    let mut lines = vec![format!(
        "  members  {}",
        members
            .iter()
            .map(|it| it.display_name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    )];
    let expenses = context.expense_repository.list_active(&context.group_id)?;
    if expenses.is_empty() {
        lines.push("  expenses none".to_string());
        return Ok(lines.join("\n"));
    }
    lines.extend(expenses.iter().map(|it| {
        format!(
            "  expense  {} {} {} ({})",
            it.description,
            format_cents(it.amount),
            it.currency,
            it.split_type.name()
        )
    }));
    let name_of: HashMap<&MemberId, &str> = members.iter().map(|it| (&it.id, it.display_name.as_str())).collect();
    let mut balances: Vec<(MemberId, Cents)> = compute_balances(DEFAULT_CURRENCY, &expenses, &[]).into_iter().collect();
    // Kotlin's sortedBy on a nullable name puts members outside the group first.
    balances.sort_by(|(a, _), (b, _)| match (name_of.get(a), name_of.get(b)) {
        (Some(a), Some(b)) => kt_cmp(a, b),
        (a, b) => a.is_some().cmp(&b.is_some()),
    });
    lines.push("  balances".to_string());
    lines.extend(balances.iter().map(|(member_id, balance)| {
        let name = name_of.get(member_id).copied().unwrap_or(member_id.value());
        format!("    {name} {}", format_cents(*balance))
    }));
    Ok(lines.join("\n"))
}
