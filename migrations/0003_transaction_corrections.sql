-- Retain row identities so stale requests cannot affect a reused SQLite id.
ALTER TABLE expenses ADD COLUMN deleted INTEGER NOT NULL DEFAULT 0 CHECK(deleted IN (0,1));
ALTER TABLE goodbudget_history ADD COLUMN deleted INTEGER NOT NULL DEFAULT 0 CHECK(deleted IN (0,1));
ALTER TABLE goodbudget_history ADD COLUMN revision INTEGER NOT NULL DEFAULT 1;
-- Original fields generate the CSV fingerprint. Keep user corrections separate.
ALTER TABLE goodbudget_history ADD COLUMN correction TEXT CHECK(json_valid(correction) OR correction IS NULL);

CREATE VIEW active_history AS
SELECT id,revision,kind,details,
       coalesce(correction->>'posted',posted) AS posted,
       coalesce(correction->>'name',name) AS name,
       coalesce(correction->>'account',account) AS account,
       coalesce(correction->>'notes',notes) AS notes,
       coalesce(correction->>'envelope',envelope) AS envelope,
       coalesce(correction->>'cents',cents) AS cents,
       coalesce(correction->>'spending',spending) AS spending
FROM goodbudget_history WHERE deleted=0;
