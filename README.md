# Envelope Budget

A single-household budgeting app with a React frontend, an Axum API and
SQLite. Each month starts empty. Enter your available money, assign it to envelopes and record expenses. Amounts are stored in integer cents.

## Start locally

Install Rust and Cargo, a C compiler, Node.js and npm, and Bash.
SQLite is bundled with the Rust driver. Run from the repository root.

```sh
./start.sh
```

Choose a unique household password at the first prompt.
Open **http://localhost:3000** or **http://127.0.0.1:3000**. There is no username,
public registration or default password. Anyone with the password shares
full access to the same budget.

The script saves the password hash in `.env.owner-hash`. SQLite creates
`budget.db` in the project root and SQLx applies migrations on startup.
Both files are ignored by Git. Stop with Ctrl+C. To back up the budget,
stop the app and copy `budget.db` to a private location. Run
`./start.sh --reset-password` with the app stopped to change the password.

### Moving an existing PostgreSQL budget

The first SQLite launch starts empty. It leaves the old Docker volume untouched.
If you have existing data, stop the app after the first launch, before entering
anything. Back up PostgreSQL first. With the original Docker context, volume,
and `.env.db-password` available, run from the same project directory:

```sh
export POSTGRES_PASSWORD="$(cat .env.db-password)"
docker compose -f compose.postgres.yaml up -d --wait db
python3 migrate_postgres.py
docker compose -f compose.postgres.yaml stop db
unset POSTGRES_PASSWORD
./start.sh
```

The one-time utility requires Python 3 with SQLite 3.38+ and the previous
four PostgreSQL migrations. It reads a consistent snapshot, copies all four
tables in one transaction and refuses a nonempty destination. Verify the
reported counts and monthly balances before retiring the old volume.
Docker is only needed to access the old database.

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

## Correct or delete transactions

Select the pencil beside any transaction on Overview or Transactions.
Change its merchant, expense amount, date or envelope and select **Save changes**.
Choosing a different month loads that month’s envelopes. Create the destination
envelope first if needed. The app moves the purchase, recalculates both months
and opens the destination month. If another session edited the purchase,
refresh and review the latest values before trying again.

For Goodbudget rows you can also change account, notes and direction. Money
in is history only. For money out, select **Count as spending** and choose
an envelope to include the amount in your budget.

To remove one transaction, select **Delete** in its edit dialog and confirm.
Canceling the confirmation keeps your unsaved edits.

On **Transactions**, select rows individually or use **Select all** for the
current month and search results. Changing the search or month clears the
selection. Review the count and spending change before confirming deletion.
If any selected record has changed, the entire operation is canceled.

Deleted rows are hidden and excluded from calculations. Their records
remain in SQLite. There is no undo in the app. Original Goodbudget fields
are kept for duplicate detection so importing the same file again preserves
your corrections and skips deleted rows.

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
purchases within one file are preserved. Rows changed in the source CSV can count as new. A manual expense with the same date, envelope,
merchant and amount triggers a warning. Resolve overlaps in a copy of the CSV
before saving. The importer preserves funding splits as transaction details
without inferring monthly spending limits. Balanced envelope movements with
matching dates and names but no account default to history only. Back up your database before large imports.
Limits are 8 MiB of CSV, 50,000 rows and 12 MiB of JSON per request.
Allow that request size in any reverse proxy.

Restart the app after upgrades to apply migrations. Run CSV tests with
`node frontend/goodbudget.test.mjs` on Node 24 or later.

## Development and tests

For live reload, start the API with
`APP_ORIGIN=http://127.0.0.1:5173 ./start.sh`, then run
`cd frontend && npm run dev` in a second terminal. Open http://127.0.0.1:5173.
Vite proxies /api to Rust. To view the separate offline demo, run
`npm run preview` in frontend and open dist/preview.html as a local file.
The demo uses browser storage. It never imports sample data into SQLite.

Run `cargo test` from the root. SQLx creates an isolated SQLite test database
for the HTTP router tests.

## Hosting

Keep the local setup private. For hosting, build the frontend with
`cd frontend && npm install && npm run build`. Run `cargo build --release`
from the repository root. Supply the following environment variables to
the server through a secret manager or protected service configuration.

- `DATABASE_URL` points to a private, writable SQLite file on local storage,
  e.g. `sqlite:///var/lib/envelope/budget.db?mode=rwc`. Restrict access to
  its directory to the application account.
- `OWNER_HASH` is the exact output of `cargo run --quiet -- hash-password`.
  Preserve the dollar signs in the hash.
- `APP_ORIGIN` is the exact HTTPS origin, e.g. `https://budget.example.org`
  without a trailing slash. HTTPS enables Secure, host-only session cookies.

Run `./target/release/envelope-budget` from the repository root. Put an HTTPS
reverse proxy on the same host in front of 127.0.0.1:3000, preserve Origin,
disable API caching and rate-limit login attempts per client. Serve only the app through the proxy, never the project directory
or Vite dev server. Back up SQLite before storing real financial data.

Use one application process. Sessions expire after 12 hours or a restart.
The server permits six login attempts per minute across the household.
All budget reads and writes require a session. Writes also require the
configured Origin and X-Budget header. The public frontend contains no
household records. Bank sync is not implemented.
