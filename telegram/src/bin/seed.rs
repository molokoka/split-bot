use std::rc::Rc;

use split_storage::{
    SqliteExpenseRepository, SqliteGroupRepository, SqliteMemberRepository, SqlitePlatformDirectory,
    connect_database_from_env,
};
use split_telegram::identity::{IdentityResolver, IdentityResolving};
use split_telegram::seed::{SCENARIO_NAMES, ScenarioContext, apply_scenario, report, usage};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "list" {
        println!("{}", usage());
        return Ok(());
    }
    let external_chat_id = &args[0];
    let scenario = args.get(1).map_or(SCENARIO_NAMES[0], String::as_str);
    if !SCENARIO_NAMES.contains(&scenario) {
        eprintln!("Unknown scenario \"{scenario}\".");
        println!("{}", usage());
        return Ok(());
    }

    let db = connect_database_from_env()?;
    let member_repository = Rc::new(SqliteMemberRepository::new(db.clone()));
    let resolver = Rc::new(IdentityResolver::new(
        Rc::new(SqlitePlatformDirectory::new(db.clone())),
        member_repository.clone(),
        Rc::new(SqliteGroupRepository::new(db.clone())),
    ));
    let group_id = resolver.resolve_group(external_chat_id)?;
    let context = ScenarioContext::new(resolver, Rc::new(SqliteExpenseRepository::new(db)), group_id.clone());

    apply_scenario(scenario, &context)?;

    println!(
        "Applied \"{scenario}\" to chat {external_chat_id} (group {})",
        group_id.value()
    );
    println!("{}", report(&context, member_repository.as_ref())?);
    Ok(())
}
