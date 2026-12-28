CREATE TABLE digest_entry (
    day TEXT NOT NULL,
    position INTEGER NOT NULL,
    concept TEXT NOT NULL REFERENCES concept(slug),
    confirmed INTEGER NOT NULL CHECK (confirmed IN (0, 1)),
    PRIMARY KEY (day, position)
);

CREATE TABLE daily_run (
    job TEXT NOT NULL,
    day TEXT NOT NULL,
    PRIMARY KEY (job, day)
);
