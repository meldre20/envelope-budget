# Envelope Budget

A single-household budgeting app with a React frontend, an Axum API and
SQLite. Cash and envelope balances carry forward across months. Enter your available money, assign it to envelopes and record expenses. Amounts are stored in integer cents.

## Start locally

On Linux or macOS, install stable Rust with Cargo, a C compiler, Node.js
24 or later with npm, and Bash. The release checks use Rust 1.92 locally
and the stable toolchain in CI. SQLite is bundled with the Rust driver.
Run the following command from the repository root. The first build needs
network access to download dependencies.

```sh
./start.sh
```

Choose a unique household password at the first prompt.
Open **http://localhost:3000** or **http://127.0.0.1:3000**. There is no username,
public registration or default password. Anyone with the password shares
full access to the same budget.

The script saves the password hash in `.env.owner-hash`. SQLite creates
`budget.db` in the project root and SQLx applies migrations on startup.
Both files are ignored by Git. Stop with Ctrl+C. Run
`./start.sh --reset-password` with the app stopped to change the password.

### Configuration and updates

The defaults work without a configuration file. For local overrides, copy
`.env.example` to `.env` if one doesn't already exist. Only use trusted
settings because `start.sh` sources this file as Bash. Its values take
precedence over variables set in your terminal.

- `BIND_ADDR` defaults to `127.0.0.1:3000`. Keep this for local use or HTTPS proxying.
- `APP_ORIGIN` is the browser address including scheme and any nonstandard port, with no trailing slash.
- `ALLOW_LOCALHOST` defaults to `false`. Enable it for [local access alongside HTTPS](#use-localhost-alongside-tailscale-serve).
- `DATABASE_URL` defaults to `sqlite://budget.db?mode=rwc`. Use a local disk and an existing parent directory. Keep live databases out of file sync folders.
- `BUDGET_BACKUP_DIR` selects the private snapshot directory described below.

Before updating, make a manual backup. Stop the app, pull the new code,
then run `./start.sh` again. Startup uses both lockfiles and runs `npm ci`
when the frontend manifests, Node version or platform change. Git transfers
code only. To access one budget on multiple devices, connect them to the
same running server.

### Back up and restore SQLite

Each launch saves a verified snapshot of an existing, nonempty database
before applying migrations. If the snapshot fails, startup stops. The app
keeps the ten most recent startup snapshots. Manual and pre-restore copies
remain until you remove them.

```sh
./start.sh backup
./start.sh backups
```

The first command takes a snapshot even while the app is running. The
second lists full paths. Names include the UTC date and time. By default
copies live under `~/.local/state/envelope-budget/backups/budget.db/`.
The app uses `XDG_STATE_HOME` when set. Set `BUDGET_BACKUP_DIR` to a
dedicated private directory to override the location. Use separate directories
for databases with the same filename. Keep the same environment for every
command. The directory must be owner-only (0700). Copies are private (0600)
and unencrypted. Keep a separate protected copy off the machine.

To restore, stop the server and close other database tools. Choose a trusted
file from the list and substitute its full path below.

```sh
./start.sh restore "/full/path/to/backup.db"
./start.sh
```

Restore checks and migrates a temporary copy, preserves the current database
as a `pre-restore-` snapshot, then atomically replaces the database. To undo,
restore that pre-restore file. The password remains unchanged. These commands
also work directly on the compiled Linux or macOS binary with `DATABASE_URL`
set. Local file access is required.

## Money and envelopes

1. If importing existing expenses already reflected in your balance, import them first.
2. Select **Set balance** and enter the cash you have now, including money already set aside. An unset balance stays blank until you enter it.
3. Create envelopes on the Envelopes tab. Select **Assign money** and enter the amount you want remaining in each envelope. You can leave cash unassigned.
4. Record a purchase. It reduces both your cash balance and the selected envelope. Moving money between envelopes leaves cash unchanged.

For example, with $1,000 on hand, assigning $300 to groceries leaves $700
unassigned. Spending $40 on groceries leaves $960 in cash, $260 in groceries
and $700 unassigned. If an envelope goes negative, its deficit reduces **In envelopes**.
**Left to assign** stays unchanged. To cover a deficit, raise that envelope
to zero using unassigned cash or move money from another envelope.

The balance is manual. After a deposit, update **Money I have** to your new
current balance. Each envelope has one ongoing balance. Transactions marked
history only never affect spending or cash.

### Rename or delete an envelope

On **Envelopes**, select **Manage** beside an envelope. Save a new name
to update every month. Previous names stay reserved for that envelope so
Goodbudget exports using an older label still match. You can rename an
envelope back to one of its previous names.

To delete an unused envelope, choose **Delete envelope**, review the name
and confirm. Move any assigned money out first using **Assign money**.
Transaction history blocks deletion even at a zero balance. This includes
retained deleted records, imported credits and allocation details. The
server checks eligibility again when you confirm. Deleted envelopes no
longer appear in the app. Reusing the name creates a new identity.

### Spending history

Use the month controls below the balances to browse spending and transactions.
In the chart, choose **All time** to include all recorded spending while
keeping the transaction list on the selected month. Hover over a slice, tap
it or focus it with the keyboard to see its envelope, amount and share.

On upgrade, the latest month with a saved balance is the starting month.
If no balance has been saved, setting one starts tracking in the current month.
The app groups matching envelope names across months, preserves the starting
month's assignments and subtracts spending from that month onward. Earlier
purchases still appear in reports without being deducted again. Backdated
corrections within the tracking period update live balances. Changing the
report month does not change balances. No scheduled transaction system is in
use, so any future-dated purchase you enter counts immediately.

Run the calculation tests with `node frontend/balances.test.mjs`.

## Correct or delete transactions

Select the pencil beside any transaction on Overview or Transactions.
Change its merchant, expense amount, date or envelope and select **Save changes**.
The same envelopes are available for every date. Moving a purchase updates
both monthly reports and opens the destination month. If another session edited the purchase,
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
4. Select **Check database**. This stages records in a temporary table and rolls back the preview. Review the number of new envelopes, existing imports and possible overlaps with manual expenses. No transactions are saved during this check.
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

For live reload, first comment out conflicting `APP_ORIGIN`, `BIND_ADDR`
and `ALLOW_LOCALHOST` overrides in `.env`. Start the API with
`APP_ORIGIN=http://127.0.0.1:5173 ./start.sh`, then run
`cd frontend && npm run dev` in a second terminal. Open http://127.0.0.1:5173.
Vite proxies /api to Rust. To view the separate offline demo, run
`npm run preview` in frontend and open dist/preview.html as a local file.
The demo uses browser storage. It never imports sample data into SQLite.

Run the same checks as CI from the repository root. The Rust checks need
rustfmt and Clippy. SQLx runs the router tests on isolated SQLite databases.

```sh
bash -n start.sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
(cd frontend && npm ci && node --test *.test.mjs && npm run build)
```

The optional CSV validation test is skipped by default. To include it, run
`GOODBUDGET_CSV=/path/to/sample.csv cargo test --locked -- --include-ignored`.
Keep private exports outside the checkout. When changing frontend dependencies,
commit both `package.json` and `package-lock.json`.

## Use localhost alongside Tailscale Serve

On a machine already connected to your tailnet, run
`tailscale serve --bg 3000` with administrator privileges if required.
Check the forwarding destination with `tailscale serve status`.
Set these values in
the project root's private `.env`. Replace the example hostname with the
HTTPS hostname from `tailscale serve status`.

```dotenv
BIND_ADDR=127.0.0.1:3000
APP_ORIGIN=https://your-device.your-tailnet.ts.net
ALLOW_LOCALHOST=true
```

Restart `./start.sh`. Sign in separately on the HTTPS URL and on
`http://localhost:3000` or `http://127.0.0.1:3000`. They share the same
budget. Signing out on one address leaves other sessions active.
Omit `ALLOW_LOCALHOST` or set it to `false` to allow only the configured
HTTPS origin. The listener stays on loopback in either case.

## Troubleshooting

- **Sign-in rejected** — Compare the browser address with `APP_ORIGIN`, including the scheme and port. Restart after editing `.env`. For local sign-in alongside HTTPS, enable `ALLOW_LOCALHOST`.
- **Address already in use** — Stop the other server before starting a second instance. Keep one server per database.
- **Missing frontend packages** — Run `(cd frontend && npm ci --include=dev)` and retry `./start.sh`. Check the Node version with `node -v`.
- **Unexpected empty budget** — Stop the app and check `DATABASE_URL` before entering data. A new file path creates a new budget. Check `./start.sh backups` using the original database and backup settings.

## Hosting

Keep the local setup private. For hosting, build the frontend with
`cd frontend && npm ci --include=dev && npm run build`. Run `cargo build --locked --release`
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
