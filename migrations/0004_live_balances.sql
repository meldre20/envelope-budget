-- Monthly rows remain intact for historical purchases and legacy transfers.
-- The first row for each name supplies its stable public ID.
CREATE VIEW envelope_catalog AS
SELECT min(id) AS id, name FROM envelopes GROUP BY lower(name);

-- Keep the latest funded month as a fixed starting point. Older history
-- contributes to reports only. Subsequent assignments update this same row.
CREATE VIEW balance_anchor AS
SELECT coalesce(max(period),date('now','localtime','start of month')) AS period
FROM monthly_funds;

CREATE VIEW spending_by_month AS
SELECT period,lower(name) AS category,sum(amount) AS amount
FROM (
    SELECT e.period,e.name,x.amount_cents AS amount
    FROM expenses x JOIN envelopes e ON e.id=x.envelope_id WHERE NOT x.deleted
    UNION ALL
    SELECT date(posted,'start of month'),envelope,-cents FROM active_history WHERE spending
) GROUP BY period,lower(name);

CREATE VIEW live_envelopes AS
WITH totals AS (
    SELECT category,sum(amount) AS lifetime,
           sum(CASE WHEN s.period>=a.period THEN amount ELSE 0 END) AS spent
    FROM spending_by_month s CROSS JOIN balance_anchor a GROUP BY category
)
SELECT c.id,c.name,coalesce(e.limit_cents,0) AS amount,
       coalesce(t.spent,0) AS spent,coalesce(t.lifetime,0) AS lifetime
FROM envelope_catalog c CROSS JOIN balance_anchor a
LEFT JOIN envelopes e ON lower(e.name)=lower(c.name) AND e.period=a.period
LEFT JOIN totals t ON t.category=lower(c.name);
