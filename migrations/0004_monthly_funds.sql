-- The entered balance plus any expenses already recorded when it was set.
-- A missing row means the household has not entered a balance for this month.
CREATE TABLE monthly_funds (
    period date PRIMARY KEY CHECK (extract(day FROM period) = 1),
    funds_cents bigint NOT NULL CHECK (funds_cents >= 0),
    revision bigint NOT NULL DEFAULT 1
);
