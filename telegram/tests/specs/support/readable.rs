use std::sync::LazyLock;

use regex::Regex;
use split_telegram::api::{RichBlockTable, RichBlockTableCell};

use super::transcript::{ChatEvent, html_messages, render_table, visible_buttons};

static TABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<table[^>]*>(.*?)</table>").unwrap());
static CELL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<t[hd][^>]*>(.*?)</t[hd]>").unwrap());

pub fn readable_html(html: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest = html;
    while let Some(table) = TABLE.captures(rest) {
        let whole = table.get(0).unwrap();
        lines.extend(text_lines(&rest[..whole.start()]));
        lines.extend(table_lines(&table[1]));
        rest = &rest[whole.end()..];
    }
    lines.extend(text_lines(rest));
    lines
}

fn table_lines(rows: &str) -> Vec<String> {
    let cells = rows
        .split("</tr>")
        .map(|row| {
            CELL.captures_iter(row)
                .map(|cell| RichBlockTableCell::new(plain_text(&cell[1])))
                .collect::<Vec<_>>()
        })
        .filter(|row| !row.is_empty())
        .collect();
    render_table(&RichBlockTable { cells, caption: None })
}

fn text_lines(html: &str) -> Vec<String> {
    plain_text(html)
        .trim_matches('\n')
        .lines()
        .map(str::to_string)
        .collect()
}

fn plain_text(html: &str) -> String {
    let shown = [
        ("<h3>", "# "),
        ("</h3>", ""),
        ("<p>", ""),
        ("</p>", ""),
        ("<b>", ""),
        ("</b>", ""),
        ("<i>", ""),
        ("</i>", ""),
        ("<tg-spoiler>", "(hidden: "),
        ("</tg-spoiler>", ")"),
        ("<br>", "\n"),
    ]
    .iter()
    .fold(html.to_string(), |text, (tag, shown)| text.replace(tag, shown));
    assert!(!shown.contains('<'), "the readable view knows no such tag: {shown}");
    shown.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

pub fn message_showing(events: &[ChatEvent], shown: &str, label: &str) -> Result<i64, String> {
    let with_button: Vec<i64> = visible_buttons(events, label).into_iter().map(|it| it.0).collect();
    let matches: Vec<i64> = html_messages(events)
        .into_iter()
        .filter(|(message_id, _)| with_button.contains(message_id))
        .filter(|(_, html)| readable_html(html).first().is_some_and(|it| it.contains(shown)))
        .map(|(message_id, _)| message_id)
        .collect();
    match matches[..] {
        [message_id] => Ok(message_id),
        [] => Err(format!("No message headed \"{shown}\" has a button \"{label}\".")),
        _ => Err(format!(
            "Messages {matches:?} are all headed \"{shown}\" with a button \"{label}\"."
        )),
    }
}
