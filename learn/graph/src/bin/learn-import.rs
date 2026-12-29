use anyhow::{Context, bail};
use learn_core::contracts::TermList;
use learn_graph::{ConceptRepository, SqliteConceptRepository, import_day, read_distilled_day};
use split_storage::connect_database;

const USAGE: &str = "usage: learn-import --db PATH < distilled-day.json";

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [flag, path] = args.as_slice() else {
        bail!(USAGE);
    };
    if flag != "--db" {
        bail!(USAGE);
    }

    let input = std::io::read_to_string(std::io::stdin()).context("reading the distilled day")?;
    let day = read_distilled_day(&input)?;
    let db = connect_database(path).context("opening the database")?;
    import_day(&db, &day)?;
    let terms = SqliteConceptRepository::new(db).terms()?;
    println!("{}", serde_json::to_string(&TermList { terms })?);
    Ok(())
}
