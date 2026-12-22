CREATE TABLE envelopes (
    id integer GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    period date NOT NULL CHECK (extract(day FROM period) = 1),
    name text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 45),
    limit_cents bigint NOT NULL CHECK (limit_cents BETWEEN 1 AND 9999999900)
);
CREATE UNIQUE INDEX envelope_names ON envelopes (period, lower(name));

CREATE TABLE expenses (
    id integer GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    envelope_id integer NOT NULL REFERENCES envelopes(id),
    merchant text NOT NULL CHECK (length(btrim(merchant)) BETWEEN 1 AND 45),
    amount_cents bigint NOT NULL CHECK (amount_cents BETWEEN 1 AND 9999999900),
    day integer NOT NULL CHECK (day BETWEEN 1 AND 31)
);
CREATE INDEX expenses_by_envelope ON expenses (envelope_id);
