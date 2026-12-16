use std::rc::Rc;

use split_core::{ExpenseRepository, MemberRepository, SplitType};
use split_storage::SqliteExpenseRepository;
use split_telegram::seed::{SCENARIO_NAMES, ScenarioContext, apply_scenario, report, usage};

use crate::support::World;

fn seeded(w: &World, scenario: &str) -> ScenarioContext {
    let group_id = w.group("-555");
    let context = ScenarioContext::new(
        w.resolver.clone(),
        Rc::new(SqliteExpenseRepository::new(w.db.clone())),
        group_id,
    );
    apply_scenario(scenario, &context).unwrap();
    context
}

#[test]
fn lists_every_scenario_in_its_usage() {
    assert_eq!(SCENARIO_NAMES, ["members", "expenses", "unbalanced", "big-group"]);
    assert_eq!(
        usage(),
        "Usage: seed <chatId> [scenario]   (default: members)
Scenarios:
  members      Three members and nothing else — enough to drive /split by hand
  expenses     members, plus one expense of each split type across a few days
  unbalanced   Debts arranged in a chain, so /settle_suggest has something to simplify
  big-group    Eight members, to see how the tables and keyboards hold up when lists get long"
    );
}

#[test]
fn the_members_scenario_adds_three_members_to_the_group() {
    let w = World::new();
    let context = seeded(&w, "members");

    let names: Vec<String> = w
        .member_repository
        .find_by_group(&context.group_id)
        .unwrap()
        .into_iter()
        .map(|it| it.display_name)
        .collect();
    assert_eq!(names.len(), 3);
    for name in ["Alice", "Bobby", "Carol"] {
        assert!(names.contains(&name.to_string()));
    }
}

#[test]
fn the_expenses_scenario_records_one_expense_of_each_split_type() {
    let w = World::new();
    let context = seeded(&w, "expenses");

    let mut expenses = w.expense_repository.list_active(&context.group_id).unwrap();
    expenses.sort_by_key(|it| it.created_at);
    let summary: Vec<_> = expenses
        .iter()
        .map(|it| (it.description.as_str(), it.amount, it.split_type))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("dinner", 9000, SplitType::Exact),
            ("lunch", 3000, SplitType::Equal),
            ("taxi", 2400, SplitType::Shares)
        ]
    );
}

#[test]
fn rerunning_a_scenario_leaves_members_already_present_alone() {
    let w = World::new();
    let context = seeded(&w, "members");
    apply_scenario("members", &context).unwrap();

    assert_eq!(w.member_repository.find_by_group(&context.group_id).unwrap().len(), 3);
}

#[test]
fn an_unknown_scenario_is_refused() {
    let w = World::new();
    let context = ScenarioContext::new(
        w.resolver.clone(),
        Rc::new(SqliteExpenseRepository::new(w.db.clone())),
        w.group("-555"),
    );

    assert!(apply_scenario("nope", &context).is_err());
}

#[test]
fn the_report_lists_members_expenses_and_net_balances() {
    let w = World::new();
    let context = seeded(&w, "unbalanced");

    let report = report(&context, w.member_repository.as_ref()).unwrap();

    let lines: Vec<&str> = report.lines().collect();
    assert!(lines[0].starts_with("  members  "));
    assert!(lines.contains(&"  expense  groceries 60.00 USD (EXACT)"));
    assert!(lines.contains(&"  balances"));
    assert_eq!(
        &lines[lines.len() - 3..],
        ["    Alice 27.00", "    Bobby -15.00", "    Carol -12.00"]
    );
}
