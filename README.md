# Go beyond your stack — learning path service

**Stack I built in: Rust.** Interface: REST API plus a web UI, served by the same Rust binary.

The service stores a skill profile, computes the gap between the profile and a goal, builds a
learning path over the skill graph, tracks progress as steps are completed, and uses an LLM to
explain each step and to turn free-text goals into skills — with a deterministic graph-only
fallback when the model call fails.

## How to run it locally

Prereqs: Rust (`cargo`), and Node only if you want to rebuild the UI.

On Windows, `cargo build` needs a C toolchain in `PATH` (MSVC Build Tools, or a MinGW-w64
install), because the bundled SQLite is compiled from C source. `winget install Microsoft.VisualStudio.2022.BuildTools`
with the "Desktop development with C++" workload is the usual route.

```bash
# 1. build the UI (one time; the Rust binary serves it)
cd frontend
npm install
npm run build

# 2. run the service: API + UI on http://127.0.0.1:8080
cd ../backend
cargo run --release
```

Open `http://127.0.0.1:8080`. The SQLite file `beyond.db` is created next to the binary and
seeded from `backend/data/skills.json`.

Configuration lives in `.env` at the repo root. Copy `.env.example` to `.env` (gitignored) and
fill in; every default works with an empty file, so the service runs with no configuration at
all. A variable set in the shell overrides the file, so a single run can be changed without
editing `.env`. `/api/health` reports which source each value came from.

| Variable | Default | Meaning |
|---|---|---|
| `LLM_BASE_URL` | unset | OpenAI-compatible base URL, e.g. `http://localhost:1234/v1`. Unset = graph only. |
| `LLM_MODEL` | `local` | model name sent to the endpoint |
| `LLM_API_KEY` | unset | sent as `Bearer` only if set; never committed |
| `LLM_TIMEOUT_SECS` | `20` | per-call timeout. A reasoning model needs `60`: the long goal prompt plus its thinking does not fit in 20s, and the call falls back |
| `LLM_RETRIES` | `1` | retries before the fallback |
| `DB_PATH` | `beyond.db` | SQLite file |
| `BIND_ADDR` | `127.0.0.1:8080` | listen address |
| `UI_DIST` | `../frontend/dist` | where the built UI lives |

**No secrets are stored anywhere** — not in the repo, not in the database, not in `.env`.
`.env.example` is the committed template; it contains no key.

For the frontend dev server (hot reload), `npm run dev` in `frontend/` proxies `/api` to the Rust
service.

## Plain-HTML demo UI (no Node needed)

`html/` is the demo UI: one `index.html`, one stylesheet, three JS files, no framework, no build
step. It is written against `contract.md` like the Vue app and is served by the same Rust binary:

```
UI_DIST=../html
```

in `.env` (or as a shell variable), then `cargo run --release` and open `http://127.0.0.1:8080`.
Same origin means no CORS, one port is the whole service, and `node` is not needed at all.
The Vue app in `frontend/` stays the full interface; `html/` is the thin demo layer for the video.


## Running the agent feature against a model

The agent layer talks to any OpenAI-compatible endpoint. For the demo I used LM Studio:

1. Start LM Studio and turn on the local server (it listens on `http://localhost:1234/v1`).
2. Put the model you loaded in LM Studio into `.env` at the repo root:

   ```
   LLM_BASE_URL=http://localhost:1234/v1
   LLM_MODEL=your-model-name
   ```

   Then run the service:

   ```bash
   cd backend
   cargo run --release
   ```

3. Ask the agent about the active step: the answer comes back with `source: "llm"`.
4. Stop the LM Studio server and ask again: the answer comes back with `source: "fallback"`,
   `degraded: true` and a note naming the failure. The UI shows the banner. Nothing breaks.

`LLM_API_KEY` is read from the environment if you use a hosted endpoint. It is never committed,
never logged, and never stored by the service.

## The five core capabilities, and where they live

| Capability | Where |
|---|---|
| Skill profile | `users`, `user_skills` (level 1–5, years of experience), goal as role/project/stack — `backend/src/store.rs`, `PUT /api/users/{id}/skills` |
| Gap analysis | `graph::requirements` + `graph::gap`: goal skills expanded up the tree, bucketed into missing / insufficient / covered. Extras can be added and removed — `POST /api/users/{id}/gap` |
| Learning path | `graph::build_path`: every required skill, parents first, ordered by depth then required level — `POST /api/users/{id}/path` |
| Progress check | `POST /api/users/{id}/steps/{step_id}/complete` raises the skill to the target level, recomputes the path, and returns the diff: what became active, what got blocked, what was added, removed or invalidated |
| Agent feature | `backend/src/agent.rs`: per-step coaching and free-text goal → skill ids, with `source`/`degraded` flags and a deterministic fallback in `backend/src/fallback.rs` |

## Demo script (for the 3-minute video)

1. Create a profile, add two skills with levels (skill profile).
2. Pick a role preset, show the gap report: missing, insufficient, covered (gap analysis).
3. Show the ordered path: prerequisites before children, with blockers (learning path).
4. Complete a step; the diff shows the child becoming active (progress check).
5. Add an extra skill, then remove a required skill; the diff shows added/blocked steps (path changes).
6. Ask the agent about the active step (agent feature). With a model server running the answer
   comes back `source: llm`.
7. Stop the model server, ask again: same shape, `source: fallback`, `degraded: true`, visible
   note naming the failure. This is the part the judges score, and it works with no model
   installed at all — on this device, with no server running, every answer is the deterministic
   graph answer.

## Tests

```bash
cd backend
cargo test
```

21 tests, all passing: 15 unit tests over the graph rules (prerequisite expansion, gap
buckets, path order, blocking, the diff), the SQLite store, the agent layer, and the config
loader; 6 integration tests that drive the five capabilities through the HTTP API with no LLM
configured, including the degraded fallback and the error shapes. `cargo fmt` and
`cargo clippy` are clean.

## Layout

```
backend/   Rust: Axum API, SQLite store, skill graph, agent layer, static UI
frontend/  Vue 3 + Vite + TypeScript interface
contract.md  the API contract the frontend is written against
.env.example  config template; .env is local and gitignored
.worklog/  decision log, linked to commits by Decision: Dn trailers
AGENTS.md  agent configuration for this repo
agent-logs/  OpenCode session transcripts, with paths, emails and account ids removed
```

`contract.md` is the boundary between the two halves: the frontend is written against it and
cannot invent endpoints.

## Rules notes

- Built in the assigned stack: Rust (Far tier for PHP). The Vue app is the interface layer.
- No client code, no client data, no secrets.
- Git history is not squashed, rebased or force-pushed.
