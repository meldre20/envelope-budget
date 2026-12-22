# Envelope Budget

Envelope Budget is a personal finance app in early development. The goal is to let you create unlimited budget envelopes, import bank transactions automatically, and review spending by category.

The planned stack is Rust with Axum, PostgreSQL, and a React frontend written in TypeScript.

## UI preview

From the repository root, run the following commands with Node.js and npm installed.

```sh
cd frontend
npm install
npm run dev
```

Open the local address printed by Vite. For a standalone copy, run
`npm run preview` and open `dist/preview.html` in a browser.

The dashboard uses sample data. Expenses and new envelopes apply to the
selected month and stay in browser storage. Use fictitious data only.
