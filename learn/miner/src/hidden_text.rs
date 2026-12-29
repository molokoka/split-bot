const HIDDEN_TAGS: [&str; 2] = ["pasted_content", "system-reminder"];

pub fn without_hidden_text(text: &str) -> String {
    HIDDEN_TAGS
        .iter()
        .fold(text.to_string(), |text, tag| without_tag(&text, tag))
        .trim()
        .to_string()
}

fn without_tag(text: &str, tag: &str) -> String {
    let opening = format!("<{tag}");
    let mut kept = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(&opening) {
        let (before, tagged) = rest.split_at(start);
        kept.push_str(before);
        match hidden_length(tagged, tag) {
            Some(length) => rest = &tagged[length..],
            None => {
                kept.push_str(&opening);
                rest = &tagged[opening.len()..];
            }
        }
    }
    kept + rest
}

// The closing tag repeats the opening tag's id, so a bare closing tag inside the paste doesn't end it.
fn hidden_length(tagged: &str, tag: &str) -> Option<usize> {
    let opening_end = tagged.find('>')? + 1;
    let body = &tagged[opening_end..];
    [format!("</{}", &tagged[1..opening_end]), format!("</{tag}>")]
        .iter()
        .find_map(|closing| body.find(closing).map(|start| opening_end + start + closing.len()))
}
