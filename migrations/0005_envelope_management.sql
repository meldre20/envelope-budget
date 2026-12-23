-- Keep retired ids out of circulation so a stale form cannot target a new envelope.
ALTER TABLE envelopes ADD COLUMN retired INTEGER NOT NULL DEFAULT 0 CHECK(retired IN (0,1));
DROP INDEX envelope_names;
CREATE UNIQUE INDEX envelope_names ON envelopes(period,lower(name)) WHERE retired=0;
CREATE VIEW open_envelopes AS SELECT * FROM envelopes WHERE retired=0;

-- A previous CSV name always points directly at the canonical row, even after
-- several renames. Keep original history fields intact for duplicate matching.
CREATE TABLE envelope_aliases (
    previous_name TEXT PRIMARY KEY COLLATE NOCASE,
    envelope_id INTEGER NOT NULL REFERENCES envelopes(id)
) STRICT;
CREATE INDEX aliases_by_envelope ON envelope_aliases(envelope_id);

DROP VIEW live_envelopes;
DROP VIEW spending_by_month;
DROP VIEW envelope_catalog;
DROP VIEW active_history;

CREATE VIEW envelope_catalog AS
SELECT min(id) AS id,name FROM open_envelopes GROUP BY lower(name);

CREATE VIEW envelope_labels AS
SELECT name AS label,id,name FROM envelope_catalog
UNION ALL
SELECT a.previous_name,e.id,e.name
FROM envelope_aliases a JOIN open_envelopes e ON e.id=a.envelope_id;

CREATE VIEW active_history AS
SELECT h.id,h.revision,h.kind,h.details,
       coalesce(h.correction->>'posted',h.posted) AS posted,
       coalesce(h.correction->>'name',h.name) AS name,
       coalesce(h.correction->>'account',h.account) AS account,
       coalesce(h.correction->>'notes',h.notes) AS notes,
       coalesce(e.name,h.correction->>'envelope',h.envelope) AS envelope,
       coalesce(h.correction->>'cents',h.cents) AS cents,
       coalesce(h.correction->>'spending',h.spending) AS spending
FROM goodbudget_history h
LEFT JOIN envelope_aliases a ON a.previous_name=coalesce(h.correction->>'envelope',h.envelope)
LEFT JOIN open_envelopes e ON e.id=a.envelope_id
WHERE h.deleted=0;

-- Include retained transaction records, even when deleted or marked history only.
CREATE VIEW envelope_safety AS
SELECT c.id,
  EXISTS(SELECT 1 FROM open_envelopes e WHERE lower(e.name)=lower(c.name)
         AND e.period=(SELECT period FROM balance_anchor) AND e.limit_cents>0) AS assigned,
  (EXISTS(SELECT 1 FROM expenses x JOIN open_envelopes e ON e.id=x.envelope_id
          WHERE lower(e.name)=lower(c.name))
   OR EXISTS(SELECT 1 FROM envelope_labels l JOIN goodbudget_history h
          ON lower(l.label)=lower(h.envelope)
          OR lower(l.label)=lower(h.correction->>'envelope')
          OR instr('||'||lower(h.details),'||'||lower(l.label)||'|')>0
          WHERE l.id=c.id)) AS history
FROM envelope_catalog c;
CREATE VIEW spending_by_month AS
SELECT period,lower(name) AS category,sum(amount) AS amount
FROM (
    SELECT e.period,e.name,x.amount_cents AS amount
    FROM expenses x JOIN open_envelopes e ON e.id=x.envelope_id WHERE NOT x.deleted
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
LEFT JOIN open_envelopes e ON lower(e.name)=lower(c.name) AND e.period=a.period
LEFT JOIN totals t ON t.category=lower(c.name);
