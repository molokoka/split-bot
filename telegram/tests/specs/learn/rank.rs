use learn_graph::ConceptStatus;

use crate::support::World;

const HEADER: &str =
    "<table bordered striped><tr><th>Term</th><th>Usage</th><th>Links</th><th>Known</th><th>Priority</th></tr>";

fn rank(w: &World) -> String {
    w.set_time("2026-12-28T06:00:00Z");
    w.owner_says("/rank");
    w.chat()
}

fn terms(table: &str) -> Vec<String> {
    table
        .split("<tr><td>")
        .skip(1)
        .map(|it| it.split("</td>").next().unwrap().to_string())
        .collect()
}

#[test]
fn rank_shows_the_top_twenty_without_skipped_concepts() {
    for count in [0, 20, 21] {
        let w = World::new();
        w.import_many(count);
        let table = rank(&w);

        let expected: Vec<String> = (1..=count.min(20)).map(|it| format!("concept {it:02}")).collect();
        assert_eq!(terms(&table), expected, "{count} concepts");
        if count == 0 {
            assert_eq!(table, "[alice] /rank\n#1 bot:\n     <p>No concepts yet.</p>");
        }
    }

    let w = World::new();
    w.import(&[("lock-file", 3), ("npm-ci", 2), ("semver", 5), ("zod", 4)]);
    w.decide("semver", ConceptStatus::Skipped);
    w.decide("npm-ci", ConceptStatus::Kept);
    w.decide("zod", ConceptStatus::Known);
    let row = |term: &str, usage: i64, known: &str, priority: &str| {
        format!(
            "<tr><td>{term}</td><td align=\"right\">{usage}</td><td align=\"right\">0</td>\
             <td align=\"right\">{known}</td><td align=\"right\">{priority}</td></tr>"
        )
    };
    assert_eq!(
        rank(&w),
        [
            "[alice] /rank".to_string(),
            "#1 bot:".to_string(),
            format!("     {HEADER}"),
            format!("     {}", row("lock file", 3, "0%", "3.00")),
            format!("     {}", row("npm ci", 2, "0%", "2.00")),
            format!("     {}</table>", row("zod", 4, "100%", "0.00")),
        ]
        .join("\n")
    );

    let w = World::new();
    w.import(&[("lock-file", 3)]);
    w.decide("lock-file", ConceptStatus::Skipped);
    assert_eq!(rank(&w), "[alice] /rank\n#1 bot:\n     <p>No concepts yet.</p>");
}
