CREATE TABLE agents (
    id INTEGER PRIMARY KEY,
    issuer TEXT NOT NULL,
    subject TEXT NOT NULL,
    registered_at INTEGER NOT NULL,
    window_end INTEGER NOT NULL DEFAULT 0,
    attempts INTEGER NOT NULL DEFAULT 0,
    last_suspension INTEGER,
    suspended_until INTEGER NOT NULL DEFAULT 0,
    blocked INTEGER NOT NULL DEFAULT 0,
    UNIQUE (issuer, subject)
);
CREATE INDEX agents_by_enrollment ON agents(issuer, registered_at);
