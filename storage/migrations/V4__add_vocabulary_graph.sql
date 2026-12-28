CREATE TABLE concept (
    slug TEXT PRIMARY KEY,
    term TEXT NOT NULL,
    definition TEXT NOT NULL,
    example TEXT NOT NULL,
    difficulty INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('candidate', 'kept', 'skipped', 'known')),
    created_day TEXT NOT NULL
);

CREATE TABLE edge (
    source TEXT NOT NULL REFERENCES concept(slug),
    target TEXT NOT NULL REFERENCES concept(slug),
    kind TEXT NOT NULL CHECK (kind IN ('asked_after', 'prerequisite_of', 'contrasts_with')),
    PRIMARY KEY (source, target, kind)
);

CREATE INDEX idx_edge_target ON edge(target);

CREATE TABLE sighting (
    concept TEXT NOT NULL REFERENCES concept(slug),
    session_id TEXT NOT NULL,
    project TEXT NOT NULL,
    day TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('asked', 'mentioned')),
    count INTEGER NOT NULL,
    PRIMARY KEY (concept, session_id, day, kind)
);

CREATE TABLE card (
    id INTEGER PRIMARY KEY,
    concept TEXT NOT NULL REFERENCES concept(slug),
    kind TEXT NOT NULL CHECK (kind IN ('recognition', 'production', 'contrast')),
    front TEXT NOT NULL,
    back TEXT NOT NULL,
    step INTEGER NOT NULL CHECK (step BETWEEN 0 AND 4),
    due_day TEXT NOT NULL,
    created_day TEXT NOT NULL
);

CREATE INDEX idx_card_concept ON card(concept);
CREATE INDEX idx_card_due_day ON card(due_day);

CREATE TABLE review (
    id INTEGER PRIMARY KEY,
    card INTEGER NOT NULL REFERENCES card(id),
    reviewed_at TEXT NOT NULL,
    grade TEXT NOT NULL CHECK (grade IN ('again', 'good', 'easy'))
);

CREATE INDEX idx_review_card ON review(card);

CREATE VIEW concept_rank AS
WITH measured AS (
    SELECT
        slug AS concept,
        (SELECT COALESCE(SUM(count), 0) FROM sighting WHERE sighting.concept = slug) AS usage,
        (SELECT COUNT(DISTINCT project) FROM sighting WHERE sighting.concept = slug) AS projects,
        (SELECT COUNT(DISTINCT day) FROM sighting WHERE sighting.concept = slug) AS days,
        (SELECT COUNT(*) FROM edge WHERE slug IN (source, target)) AS connections,
        CASE status
            WHEN 'known' THEN 1.0
            ELSE COALESCE((SELECT MAX(step) FROM card WHERE card.concept = slug) / 4.0, 0.0)
        END AS familiarity
    FROM concept
)
SELECT
    concept,
    usage,
    projects,
    days,
    connections,
    familiarity,
    (usage + connections) * (1.0 - familiarity) AS priority
FROM measured;
