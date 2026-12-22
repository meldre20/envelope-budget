# Envelope Budget

A single-household budgeting app with a React frontend, an Axum API and
PostgreSQL. Each month starts empty. Enter your available money, assign it to envelopes and record expenses. Amounts are stored in integer cents.

## Start locally

Install Rust and Cargo, Node.js and npm, OpenSSL, Bash and Docker Compose v2.
Run this from the repository root. The script tries to start Docker Desktop
when the desktop-linux context is selected. For other contexts, start Docker first.

```sh
./start.sh
```

Choose a unique household password at the first prompt.
Open **http://localhost:3000** or **http://127.0.0.1:3000**. There is no username,
public registration or default password. Anyone with the password shares
full access to the same budget.

The script generates the PostgreSQL password in `.env.db-password` and stores
an Argon2id hash in `.env.owner-hash`. Both are ignored by Git. Keep the
database password with the Compose volume. Changing that file does not change
the password on an existing database. SQLx runs migrations at startup.

Stop the app with Ctrl+C. Run `POSTGRES_PASSWORD="$(cat .env.db-password)" docker compose stop db`
to stop PostgreSQL while retaining data. Run `./start.sh --reset-password`
with the app stopped to replace the household password.

## Money and envelopes

1. Choose a month. If importing existing expenses already reflected in your balance, import them first.
2. Select **Set balance** and enter the cash you have now, including money already set aside. An unset balance stays blank until you enter it.
3. Create envelopes on the Envelopes tab. Select **Assign money** and enter the amount you want remaining in each envelope. You can leave cash unassigned.
4. Record a purchase. It reduces both your cash balance and the selected envelope. Moving money between envelopes leaves cash unchanged.

For example, with $1,000 on hand, assigning $300 to groceries leaves $700
unassigned. Spending $40 on groceries leaves $960 in cash, $260 in groceries
and $700 unassigned. If an envelope goes negative, the shortfall reduces
unassigned cash. Saving new assignments covers past spending first.

The balance is manual and monthly. There is no automatic rollover or bank
balance sync. After a deposit, update **Money I have** to the new current
balance. Existing expenses are included when setting the balance. Any expenses
added later, including backdated imports, reduce it. History-only rows have no
effect. Run the calculation tests with `node frontend/balances.test.mjs`.

## Goodbudget history

1. Use [Export CSV](https://goodbudget.com/help/customize-your-goodbudget/export-transactions/) above the Goodbudget transactions list. Keep the file outside the repository.
2. Sign in and open **Transactions → Import Goodbudget CSV**. Choose a UTF-8 CSV with Date, Name (or Payee), Envelope and Amount. Account, Notes, Type and Details are optional. Use a decimal point for cents.
3. Check the date order and expense sign first. Adjusting them resets individual selections. Review all pages, especially transfers, payments and fills. Clear the Spend checkbox for any row that should only appear in history.
4. Select **Check database**. This stages records in a temporary table and rolls back the preview. Review the number of new monthly envelopes, existing imports and possible overlaps with manual expenses. No transactions are saved during this check.
5. Select **Import history**. The view jumps to the newest imported month. Use the month picker to explore older entries.

All rows are saved, including unchecked rows. Only checked expenses reduce
envelope balances. Income and refunds appear in history without adjusting
budget totals. New spending envelopes start at $0. Use **Assign money** to fill them. Imports preserve existing assignments.

A batch is applied atomically. Reimporting identical rows skips previously
imported occurrences and keeps the original spending choices. Identical
purchases within one file are preserved. Edited rows can count as new. A manual expense with the same date, envelope,
merchant and amount triggers a warning. Resolve overlaps in a copy of the CSV
before saving. The importer preserves funding splits as transaction details
without inferring monthly spending limits. Balanced envelope movements with
matching dates and names but no account default to history only. Back up your database before large imports.
Limits are 8 MiB of CSV, 50,000 rows and 12 MiB of JSON per request.
Allow that request size in any reverse proxy.

Database errors show the failed stage and PostgreSQL code when available.
The database user needs permission to create temporary tables. Restart the
app after upgrades to apply migrations. Run CSV tests with `node frontend/goodbudget.test.mjs` on Node 24 or later.

## Development and tests

For live reload, start the API with
`APP_ORIGIN=http://127.0.0.1:5173 ./start.sh`, then run
`cd frontend && npm run dev` in a second terminal. Open http://127.0.0.1:5173.
Vite proxies /api to Rust. To view the separate offline demo, run
`npm run preview` in frontend and open dist/preview.html as a local file.
The demo uses browser storage. It never imports sample data into PostgreSQL.

With the local Compose database running, run the following from the root.

```sh
DATABASE_URL="postgres://envelope:$(cat .env.db-password)@127.0.0.1:5432/envelope" cargo test
```

The SQLx test creates a separate test database and exercises the HTTP router
including anonymous access, session handling, origin checks and persistence.
Use a development PostgreSQL role with permission to create test databases.

## Hosting

Keep the local setup private. For hosting, build the frontend with
`cd frontend && npm install && npm run build`. Run `cargo build --release`
from the repository root. Supply the following environment variables to
the server through a secret manager or protected service configuration.

- `DATABASE_URL` points to a dedicated PostgreSQL database. Grant schema
  migration and data access within that database only.
- `OWNER_HASH` is the exact output of `cargo run --quiet -- hash-password`.
  Preserve the dollar signs in the hash.
- `APP_ORIGIN` is the exact HTTPS origin, e.g. `https://budget.example.org`
  without a trailing slash. HTTPS enables Secure, host-only session cookies.

Run `./target/release/envelope-budget` from the repository root. Put an HTTPS
reverse proxy on the same host in front of 127.0.0.1:3000, preserve Origin,
disable API caching and rate-limit login attempts per client. Keep database
ports private. Serve only the app through the proxy, never the project directory
or Vite dev server. Back up PostgreSQL before storing real financial data.

Use one application process. Sessions expire after 12 hours or a restart.
The server permits six login attempts per minute across the household.
All budget reads and writes require a session. Writes also require the
configured Origin and X-Budget header. The public frontend contains no
household records. Bank sync and editing existing entries are not implemented.
