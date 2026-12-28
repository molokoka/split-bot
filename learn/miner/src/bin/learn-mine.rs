use std::path::PathBuf;

use anyhow::{Context, bail};
use learn_miner::{TermList, mine};
use time::Date;
use time::macros::format_description;

const USAGE: &str = "usage: learn-mine --day YYYY-MM-DD [--terms terms.json] [--projects-dir DIR]";

fn main() -> anyhow::Result<()> {
    let mut day = None;
    let mut terms_path = None;
    let mut projects_dir = None;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let slot = match flag.as_str() {
            "--day" => &mut day,
            "--terms" => &mut terms_path,
            "--projects-dir" => &mut projects_dir,
            _ => bail!("unknown argument {flag}\n{USAGE}"),
        };
        *slot = Some(args.next().with_context(|| format!("{flag} needs a value\n{USAGE}"))?);
    }

    let day = day.context(USAGE)?;
    let day = Date::parse(&day, format_description!("[year]-[month]-[day]"))
        .with_context(|| format!("{day} is not a day\n{USAGE}"))?;
    let terms = match terms_path {
        Some(path) => {
            let text = std::fs::read_to_string(&path).with_context(|| format!("cannot read {path}"))?;
            serde_json::from_str::<TermList>(&text)
                .with_context(|| format!("{path} is not a term list"))?
                .terms
        }
        None => Vec::new(),
    };
    let projects_dir = match projects_dir {
        Some(directory) => PathBuf::from(directory),
        None => PathBuf::from(std::env::var("HOME").context("HOME is not set")?).join(".claude/projects"),
    };

    let mining = mine(&projects_dir, day, &terms)?;
    for line in &mining.unreadable_lines {
        eprintln!("skipped {line}");
    }
    println!("{}", serde_json::to_string_pretty(&mining.mined_day)?);
    Ok(())
}
