CREATE TABLE envelopes (
    id integer PRIMARY KEY,
    period text NOT NULL CHECK (period IS date(period,'start of month')),
    name text NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 256),
    limit_cents integer NOT NULL CHECK (limit_cents BETWEEN 0 AND 9999999900)
) STRICT;
CREATE UNIQUE INDEX envelope_names ON envelopes (period, lower(name));

CREATE TABLE expenses (
    id integer PRIMARY KEY,
    envelope_id integer NOT NULL REFERENCES envelopes(id),
    merchant text NOT NULL CHECK (length(trim(merchant)) BETWEEN 1 AND 45),
    amount_cents integer NOT NULL CHECK (amount_cents BETWEEN 1 AND 9999999900),
    day integer NOT NULL CHECK (day BETWEEN 1 AND 31)
) STRICT;
CREATE INDEX expenses_by_envelope ON expenses (envelope_id);

CREATE TABLE goodbudget_history (
    id integer PRIMARY KEY,
    posted text NOT NULL,
    name text NOT NULL,
    account text NOT NULL,
    envelope text NOT NULL,
    notes text NOT NULL,
    kind text NOT NULL,
    cents integer NOT NULL CHECK (cents BETWEEN -9999999900 AND 9999999900),
    spending integer CHECK (spending IN (0,1)) NOT NULL CHECK (NOT spending OR (cents < 0 AND envelope <> '')),
    details text NOT NULL DEFAULT '',
    fingerprint text GENERATED ALWAYS AS
        (json_array(posted,name,account,envelope,notes,kind,cents)) VIRTUAL,
    occurrence integer NOT NULL,
    UNIQUE (fingerprint, occurrence)
) STRICT;
CREATE INDEX history_by_date ON goodbudget_history(posted);

-- The entered balance plus any expenses already recorded when it was set.
-- A missing row means the household has not entered a balance for this month.
CREATE TABLE monthly_funds (
    period text PRIMARY KEY CHECK (period IS date(period,'start of month')),
    funds_cents integer NOT NULL CHECK (funds_cents >= 0),
    revision integer NOT NULL DEFAULT 1
) STRICT;
