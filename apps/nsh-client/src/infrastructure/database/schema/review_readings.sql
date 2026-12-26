-- Some databases already have this table from the first saved reading.
CREATE TABLE IF NOT EXISTS review_readings (
    period TEXT PRIMARY KEY NOT NULL,
    body TEXT NOT NULL,
    facts TEXT NOT NULL,
    by TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL
);

-- Each saved result has one identity: period, start date and currency.
UPDATE review_readings SET period = period || '-CNY'
WHERE period GLOB 'week-????-??-??' OR period GLOB 'month-????-??-??';
