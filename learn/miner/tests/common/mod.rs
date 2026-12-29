#![allow(dead_code)]

use std::path::Path;

use learn_core::contracts::{Exchange, Term};
use learn_miner::{Mining, mine};
use serde_json::{Value, json};
use tempfile::TempDir;
use time::macros::date;

pub const SESSION: &str = "session-a";
pub const PROJECT: &str = "/home/me/shop";

pub struct Transcripts {
    root: TempDir,
    next_uuid: usize,
}

impl Transcripts {
    pub fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
            next_uuid: 0,
        }
    }

    pub fn of(lines: &[Value]) -> Self {
        let mut transcripts = Self::new();
        transcripts.session(SESSION, lines);
        transcripts
    }

    pub fn session(&mut self, session_id: &str, lines: &[Value]) {
        let text: String = lines
            .iter()
            .map(|line| {
                self.next_uuid += 1;
                let mut line = line.clone();
                line["sessionId"] = json!(session_id);
                if line.get("uuid").is_none() {
                    line["uuid"] = json!(format!("uuid-{}", self.next_uuid));
                }
                format!("{line}\n")
            })
            .collect();
        self.file(&format!("-home-me-shop/{session_id}.jsonl"), &text);
    }

    pub fn file(&self, relative_path: &str, text: &str) {
        let path = self.path().join(relative_path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub fn path(&self) -> &Path {
        self.root.path()
    }

    pub fn mine_with(&self, terms: &[(&str, &str)]) -> Mining {
        let terms: Vec<Term> = terms
            .iter()
            .map(|(slug, term)| Term {
                slug: slug.to_string(),
                term: term.to_string(),
            })
            .collect();
        mine(self.path(), date!(2026 - 12 - 26), &terms).unwrap()
    }

    pub fn exchanges(&self) -> Vec<Exchange> {
        self.mine_with(&[]).mined_day.exchanges
    }

    pub fn questions(&self) -> Vec<String> {
        self.exchanges().into_iter().map(|exchange| exchange.question).collect()
    }

    pub fn mentions(&self, terms: &[(&str, &str)]) -> Vec<(String, String, u32)> {
        self.mine_with(terms)
            .mined_day
            .mentions
            .into_iter()
            .map(|mention| (mention.slug, mention.session_id, mention.count))
            .collect()
    }
}

pub fn at(mut line: Value, timestamp: &str) -> Value {
    line["timestamp"] = json!(timestamp);
    line
}

pub fn with(mut line: Value, field: &str, value: Value) -> Value {
    line[field] = value;
    line
}

pub fn user(content: Value) -> Value {
    json!({
        "type": "user",
        "timestamp": "2026-12-26T10:00:00.000Z",
        "cwd": PROJECT,
        "isSidechain": false,
        "message": { "role": "user", "content": content }
    })
}

pub fn typed(text: &str) -> Value {
    with(user(json!(text)), "promptSource", json!("typed"))
}

pub fn queued_mid_turn(text: &str) -> Value {
    json!({
        "type": "attachment",
        "timestamp": "2026-12-26T10:00:00.000Z",
        "cwd": PROJECT,
        "isSidechain": false,
        "attachment": { "type": "queued_command", "commandMode": "prompt", "humanTurn": true, "prompt": text }
    })
}

pub fn assistant(text: &str) -> Value {
    assistant_blocks(json!([{ "type": "text", "text": text }]))
}

pub fn assistant_blocks(content: Value) -> Value {
    json!({
        "type": "assistant",
        "timestamp": "2026-12-26T10:00:05.000Z",
        "cwd": PROJECT,
        "isSidechain": false,
        "message": { "role": "assistant", "content": content }
    })
}
