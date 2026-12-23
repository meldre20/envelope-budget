"""Copy the legacy PostgreSQL budget into an initialized, empty SQLite database."""
import json
import sqlite3
import subprocess
import sys

TABLES = {
    "envelopes": "id,period,name,limit_cents",
    "expenses": "id,envelope_id,merchant,amount_cents,day",
    "goodbudget_history": "id,posted,name,account,envelope,notes,kind,cents,spending,details,occurrence",
    "monthly_funds": "period,funds_cents,revision",
}


def export():
    queries = ["BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY"]
    for table, columns in TABLES.items():
        queries.append(f"SELECT '{table}', row_to_json(t) FROM (SELECT {columns} FROM {table}) t")
    queries.append("COMMIT")
    result = subprocess.run(
        ["docker", "compose", "-f", "compose.postgres.yaml", "exec", "-T", "db",
         "psql", "-XqAt", "-v", "ON_ERROR_STOP=1", "-U", "envelope", "-d", "envelope"],
        input=(";\n".join(queries) + ";\n").encode(), stdout=subprocess.PIPE, check=True,
    )
    for line in result.stdout.splitlines():
        table, data = line.split(b"|", 1)
        yield table.decode(), json.loads(data)


def transfer(db, rows):
    db.execute("PRAGMA foreign_keys=ON")
    with db:
        db.execute("BEGIN IMMEDIATE")
        for table in TABLES:
            if db.execute(f"SELECT 1 FROM {table} LIMIT 1").fetchone():
                sys.exit("Destination already contains data. No changes made.")
        for table, row in rows:
            columns = TABLES[table]
            params = ",".join(":" + name for name in columns.split(","))
            db.execute(f"INSERT INTO {table} ({columns}) VALUES ({params})", row)
        for table in TABLES:
            print(table, db.execute(f"SELECT count(*) FROM {table}").fetchone()[0])


if __name__ == "__main__":
    transfer(sqlite3.connect("file:budget.db?mode=rw", uri=True), export())
