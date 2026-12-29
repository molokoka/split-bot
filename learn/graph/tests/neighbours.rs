mod common;

use common::*;
use learn_core::contracts::EdgeKind;
use learn_graph::{Edge, EdgeDirection, EdgeRepository, Neighbour, SqliteEdgeRepository};

fn neighbour(slug: &str, kind: EdgeKind, direction: EdgeDirection) -> Neighbour {
    Neighbour {
        slug: slug.into(),
        term: slug.replace('-', " "),
        kind,
        direction,
    }
}

#[test]
fn lists_the_concepts_one_edge_away_in_both_directions() {
    let t = test_database();
    import(
        &t,
        &day_file(
            "2026-12-26",
            vec![
                a_concept("npm-ci"),
                asked_after("lock-file", "npm-ci"),
                asked_after("semver", "lock-file"),
                asked_after("caret-range", "semver"),
            ],
            vec![],
        ),
    );

    assert_eq!(
        SqliteEdgeRepository::new(t.db.clone()).neighbours("lock-file").unwrap(),
        vec![
            neighbour("npm-ci", EdgeKind::AskedAfter, EdgeDirection::Outgoing),
            neighbour("semver", EdgeKind::AskedAfter, EdgeDirection::Incoming),
        ]
    );
}

#[test]
fn lists_a_concept_once_per_edge_kind() {
    let t = test_database();
    import(
        &t,
        &day_file(
            "2026-12-26",
            vec![a_concept("npm-ci"), asked_after("lock-file", "npm-ci")],
            vec![],
        ),
    );
    let edges = SqliteEdgeRepository::new(t.db.clone());
    let contrast = Edge {
        source: "lock-file".into(),
        target: "npm-ci".into(),
        kind: EdgeKind::ContrastsWith,
    };

    edges.add(&contrast).unwrap();
    edges.add(&contrast).unwrap();

    assert_eq!(
        edges.neighbours("lock-file").unwrap(),
        vec![
            neighbour("npm-ci", EdgeKind::AskedAfter, EdgeDirection::Outgoing),
            neighbour("npm-ci", EdgeKind::ContrastsWith, EdgeDirection::Outgoing),
        ]
    );
}

#[test]
fn a_concept_without_edges_has_no_neighbours() {
    let t = test_database();
    import(&t, &day_file("2026-12-26", vec![a_concept("lock-file")], vec![]));

    assert_eq!(
        SqliteEdgeRepository::new(t.db.clone()).neighbours("lock-file").unwrap(),
        vec![]
    );
}
