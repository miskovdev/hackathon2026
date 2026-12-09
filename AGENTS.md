# Agent configuration for this repo

This is the agent setup that built the solution, as it lives in the repo.

## What this repo is

A Rust service (Axum + SQLite) plus a Vue 3 interface. `README.md` is the run guide,
`contract.md` is the API boundary, `.worklog/README.md` is the decision log.

## Non-negotiables for anyone (human or agent) working here

1. **Never commit a secret.** No API keys, tokens or `.env` values in the repo, the logs,
   or anything the service stores. `LLM_API_KEY` is read from the environment, never committed.
2. **The stack is Rust.** The Vue app is the interface layer. Keep it thin: no UI component
   library, no state library, no HTTP client library. If a change adds a heavy frontend
   dependency, that is a decision for the worklog, not a silent edit.
3. **The decision log is live.** Each decision gets an ID (`D1`, `D2` …). The entry goes into
   `.worklog/README.md` in the same commit as the first code carrying it out, or an earlier
   commit. Every commit that carries a decision out ends with a trailer:

   ```
   Add retry wrapper for outbound HTTP calls

   Decision: D4
   ```

   No squash, no rebase, no force-push: that severs the link between the log and the history.
4. **The agent feature must degrade to the graph.** A handler in `backend/src/api.rs` that
   depends on the LLM must never return a failure because the model is down; `source` and
   `degraded` are part of the payload contract.
5. **Frontend code is written against `contract.md`.** Do not invent endpoints. If the API
   needs a new shape, change `contract.md` first, then the backend, then the frontend.
6. **No client code, no client data** in the repo, the demo, or the examples.

## Layout and conventions

- `backend/src/domain.rs` — types only. No logic, no I/O.
- `backend/src/graph.rs` — all path and gap logic, pure functions, unit tested.
- `backend/src/store.rs` — SQL. `tokio::sync::Mutex<Connection>`, because
  `rusqlite::Connection` is `Send` and not `Sync`; `std::sync::Mutex` breaks the shared state.
- `backend/src/agent.rs` — the only outbound LLM call. Timeout, one retry, fallback.
- `backend/src/fallback.rs` — deterministic answers. Must be testable without a model.
- Rust style: `thiserror` for domain errors, no `.unwrap()` on user data, `cargo fmt` and
  `cargo clippy` clean before a commit, tests in the module they test.
- Vue style: `<script setup>`, typed `fetch` wrapper in `src/api.ts`, loading state on every
  request, errors shown inline.

## Commands

```bash
cd backend && cargo test          # graph, store, fallback, full flow
cd backend && cargo run --release # API + UI on http://127.0.0.1:8080
cd frontend && npm run build      # type-check + build; dist/ is served by the Rust binary
```

## Model

OpenCode with Qwen 3.8 Flash Next. The agent feature in the product uses an
OpenAI-compatible endpoint set by `LLM_BASE_URL` (LM Studio local server for the demo).
