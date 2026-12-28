use anyhow::{Context, bail};
use learn_graph::{ConceptRepository, DistilledDay, SqliteConceptRepository, import_day};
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
    let day = DistilledDay::from_json(&input)?;
    let db = connect_database(path).context("opening the database")?;
    import_day(&db, &day)?;
    let terms = SqliteConceptRepository::new(db).terms()?;
    println!("{}", serde_json::json!({ "terms": terms }));
    Ok(())
}
