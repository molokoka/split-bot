use std::io;
use std::path::{Path, PathBuf};

use crate::transcript::{Message, read_line};

#[derive(Debug, thiserror::Error)]
#[error("reading {}: {source}", path.display())]
pub struct MineError {
    path: PathBuf,
    source: io::Error,
}

pub fn transcript_files(projects_dir: &Path) -> Result<Vec<PathBuf>, MineError> {
    let mut files = Vec::new();
    for project in entries(projects_dir)?.into_iter().filter(|path| path.is_dir()) {
        files.extend(
            entries(&project)?
                .into_iter()
                .filter(|path| path.is_file() && path.extension().is_some_and(|extension| extension == "jsonl")),
        );
    }
    files.sort();
    Ok(files)
}

fn entries(directory: &Path) -> Result<Vec<PathBuf>, MineError> {
    std::fs::read_dir(directory)
        .and_then(|entries| entries.map(|entry| entry.map(|entry| entry.path())).collect())
        .map_err(|source| MineError {
            path: directory.to_path_buf(),
            source,
        })
}

pub fn read_messages(path: &Path, unreadable_lines: &mut Vec<String>) -> Result<Vec<Message>, MineError> {
    let bytes = std::fs::read(path).map_err(|source| MineError {
        path: path.to_path_buf(),
        source,
    })?;
    let mut messages = Vec::new();
    for (index, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
        if line.trim_ascii().is_empty() {
            continue;
        }
        match read_line(line) {
            Ok(message) => messages.extend(message),
            Err(error) => unreadable_lines.push(format!("{}:{}: {error}", path.display(), index + 1)),
        }
    }
    Ok(messages)
}
