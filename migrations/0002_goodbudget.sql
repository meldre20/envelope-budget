-- Exports describe activity, not the amount originally budgeted.
ALTER TABLE envelopes DROP CONSTRAINT envelopes_limit_cents_check;
ALTER TABLE envelopes ADD CHECK (limit_cents BETWEEN 0 AND 9999999900);
ALTER TABLE envelopes DROP CONSTRAINT envelopes_name_check;
ALTER TABLE envelopes ADD CHECK (length(btrim(name)) BETWEEN 1 AND 256);

CREATE TABLE goodbudget_history (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    posted date NOT NULL,
    name text NOT NULL,
    account text NOT NULL,
    envelope text NOT NULL,
    notes text NOT NULL,
    kind text NOT NULL,
    cents bigint NOT NULL CHECK (cents BETWEEN -9999999900 AND 9999999900),
    spending boolean NOT NULL CHECK (NOT spending OR (cents < 0 AND envelope <> '')),
    fingerprint bytea NOT NULL,
    occurrence integer NOT NULL,
    UNIQUE (fingerprint, occurrence)
);
CREATE INDEX history_by_date ON goodbudget_history(posted);
