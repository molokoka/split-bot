use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use learn_core::contracts::{MinedDay, TermList};
use learn_distiller::{ClaudeCli, distill};
use serde::de::DeserializeOwned;

const USAGE: &str = "usage: learn-distill --mined mined-day.json [--terms terms.json]";

struct Options {
    mined: PathBuf,
    terms: Option<PathBuf>,
}

fn parse_options(mut args: impl Iterator<Item = String>) -> anyhow::Result<Options> {
    let mut mined = None;
    let mut terms = None;
    while let Some(flag) = args.next() {
        let target = match flag.as_str() {
            "--mined" => &mut mined,
            "--terms" => &mut terms,
            _ => bail!("unknown argument {flag}\n{USAGE}"),
        };
        let path = args.next().with_context(|| format!("{flag} needs a file\n{USAGE}"))?;
        *target = Some(PathBuf::from(path));
    }
    Ok(Options {
        mined: mined.with_context(|| format!("--mined is required\n{USAGE}"))?,
        terms,
    })
}

fn read_json<T: DeserializeOwned>(path: &Path) -> anyhow::Result<T> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

fn main() -> anyhow::Result<()> {
    let options = parse_options(std::env::args().skip(1))?;
    let mined: MinedDay = read_json(&options.mined)?;
    let known: TermList = match &options.terms {
        Some(path) => read_json(path)?,
        None => TermList::default(),
    };
    let distilled = distill(&mined, &known, &ClaudeCli)?;
    println!("{}", serde_json::to_string_pretty(&distilled)?);
    Ok(())
}
