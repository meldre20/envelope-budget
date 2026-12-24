# Changelog

## 0.1.0 — Unreleased

First release for a single household managing a shared budget in US dollars.

### Budgeting

- Set current cash, assign money to envelopes and carry balances across months.
- Record and correct purchases, rename envelopes and delete unused ones.
- Review monthly and all-time spending, search transactions and confirm bulk deletions.
- Preview Goodbudget CSV imports, check for duplicates and preserve corrections on reimport.

### Access and recovery

- Sign in with a shared household password from a desktop or phone. Optionally use
  Tailscale Serve for HTTPS access alongside independent localhost sessions.
- Store data locally in SQLite. Create automatic snapshots before migrations,
  make manual backups and restore a previous budget with a recovery copy.

### Before you start

- Import past spending before entering a balance that already reflects it.
- Keep a protected off-device backup. Database files and snapshots are unencrypted.
- All signed-in devices share the same permissions. Bank sync is unavailable.
