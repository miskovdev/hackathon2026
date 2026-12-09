# Work log

Record the decisions that shaped your solution, and why you made them. Pick real choices you had to weigh, not every small step. Judges and reviewers read this alongside your code, demo and agent files.

Keep it short: a few lines per field is enough. Don't put your name or other personal details in this file.

## Linking decisions to your git history

Every decision must be traceable in your commits. Follow these three rules:

1. **Give each decision an ID**: `D1`, `D2`, `D3`, and so on, in the order you make them.
2. **Log it when you make it.** Add the entry to this file in the same commit as the first code that carries the decision out, or in an earlier commit. Don't write the log at the end.
3. **Tag every commit that carries the decision out** with a trailer on the last line of the commit message.

Don't squash, rebase or force-push your history, because that removes the link between this log and your code.

## About your build

| | |
|---|---|
| Stack you built in | Rust (Far tier for a PHP home stack) |
| Interface (API, CLI, UI, other) | REST API + web UI from one port: the built Vue app (`frontend/`) and a plain-HTML demo UI (`html/`), picked by `UI_DIST` |
| Coding agent(s) and model(s) | OpenCode, Qwen 3.8 Flash Next |
| LLM used in the agent feature | Any OpenAI-compatible endpoint, via `LLM_BASE_URL` (LM Studio local server for the demo) |
| Extensions built, if any | Free-text goal matching, extras add/remove, per-goal path history, degraded-source flag in every agent payload, plain-HTML demo UI with a study kit (videos, movies, articles, Spotify embed), vertical/horizontal role filters, prefill demo data |

## Decisions

### D1. Rust is the stack; the Vue app is the interface, not a second stack

- **When:** day 1
- **Area:** architecture
- **Context:** the rules allow any interface, and the stack I built in must be the assigned Far stack (Rust). A UI has to be written in some language, and that language is TypeScript.
- **Options considered:** Rust server-rendered (Tera + HTMX), no second language; Rust + a thin Vue SPA; a full-featured Vue app.
- **Choice:** Axum backend, Vue 3 SPA, and the Rust binary serves the built `dist/` so one process on one port is the whole service.
- **Why:** the demo video needs a visible UI, and the judge scoring idiomatic Rust looks at the Rust. Keeping Vue thin (no UI library, no state library) keeps the TS small, and serving `dist/` from Rust means "run it locally" is one command. Trade-off: the frontend build step is needed before first run.
- **Agent's role:** this choice was mine, not the agent's. The agent built the Vue app against `contract.md`, which I wrote first, so the backend stayed the source of truth and the frontend could not invent endpoints.
- **Commits:** `5c1fedf` (contract + run guide), `fc6f13b` (Rust serves the UI), `b3e945c` (thin Vue interface)
- **Looking back:** same. A server-rendered version would have been safer against the "one stack" rule; with more time I'd add a headless test that drives the UI through the five capabilities.

---

### D2. SQLite seeded from `skills.json`, hand-written queries, no ORM

- **When:** day 1
- **Area:** data
- **Context:** the service needs to store profiles, goal requirements and path history, and must run locally with one command.
- **Options considered:** `sqlx` (async, compile-time checked queries, offline macros), `rusqlite` with a hand-written store, JSON files on disk.
- **Choice:** `rusqlite` with the bundled SQLite build, a hand-written `Store`, and a schema created on startup.
- **Why:** one embedded database, no server, and path history is natural as rows (`paths` + `path_steps`). `sqlx` codegen was the heavier build for a five-day window, and JSON files make "what changed in the path" awkward to answer. Trade-off: hand-written SQL, no compile-time query checking.
- **Agent's role:** the agent wrote the schema and the store. I corrected its mutex: `std::sync::Mutex<Connection>` makes the shared state `!Sync` because `rusqlite::Connection` is `Send` but not `Sync`; `tokio::sync::Mutex` fixes it and lets the lock cross an `await`.
- **Commits:** `e180d7f`
- **Looking back:** same. `sqlx` would be the right call for a longer build.

---

### D3. Tree depth is the prerequisite relation, one level lower per generation

- **When:** day 1
- **Area:** architecture
- **Context:** `skills.json` gives one relation only: `parent_id`. There are no prerequisite edges, so a gap analysis has to invent a rule.
- **Options considered:** hand-write prerequisite edges for all 100 skills; treat the parent chain as the prerequisite chain; let the LLM decide prerequisites.
- **Choice:** the parent chain is the prerequisite chain. A requirement at level L pulls its direct parent in at L-1, its grandparent at L-2, floored at 1, and the strongest demand for a skill always wins.
- **Why:** deterministic, testable, and the reason string in the response explains itself in the UI (`prerequisite of PostgreSQL`). An LLM-chosen prerequisite list would make the path unrepeatable between calls, which kills the progress check.
- **Agent's role:** the agent's first version let an added extra skill lower the requirement the role asked for. I asked for the merge that keeps the strongest demand, and for the `reason`/`prerequisite_of` fields.
- **Commits:** `0ee2033`
- **Looking back:** same for a five-day window. A real product needs a real prerequisites table; this rule is an explicit assumption, not a fact about the taxonomy.

---

### D4. Recompute the path from scratch on every mutation, and the diff is the progress check

- **When:** day 1
- **Area:** architecture
- **Context:** the rules ask what happens when a step is done, what comes next, and what happens if the path changes.
- **Options considered:** mutate the stored step statuses in place; recompute everything from the goal and the user's levels, persist a new path, and report the difference.
- **Choice:** recompute and diff. Every mutation (complete a step, add/remove a skill, change goal, add/remove an extra) rebuilds the path and returns `newly_active`, `newly_blocked`, `added_steps`, `removed_steps`, `invalidated_steps`.
- **Why:** the path change falls out of the recomputation instead of being a hand-written message, so "the path changed underneath you" is real behaviour. Steps that a goal change stops needing show up as removed; steps that lose their prerequisite show up as blocked. Trade-off: path rows accumulate, so the DB keeps a history I do not expose in the UI.
- **Agent's role:** the agent wrote the recomputation. I added the diff and the rule that `blocked_by` is persisted as JSON, so blockers survive a reload and show in the UI.
- **Commits:** `0ee2033` (builder and diff), `fc6f13b` (persisted `blocked_by`), `f54e827` (the diff asserted in the API test)
- **Looking back:** same. I'd expose the path history as a timeline next.

---

### D5. The agent feature degrades to the graph; it never returns a failure to the UI

- **When:** day 1
- **Area:** agent setup
- **Context:** the rules score the agent feature "including when an LLM call fails".
- **Options considered:** return 502 when the model fails; keep a deterministic graph-only fallback; cache the last good answer and serve it.
- **Choice:** timeout with one retry, then a deterministic fallback. Every agent payload carries `source` (`llm` | `fallback`) and `degraded`, and the UI shows the note when the call failed.
- **Why:** the failure path is the scored part, so it must be visible and provable on screen: stop the model server mid-demo and the answer is still correct, marked as degraded. The fallback is the skill graph plus level arithmetic, so it is not a canned string. I also validate the ids the model returns against the graph, so an invented skill id is dropped. Trade-off: no cache, so a failing model costs the full timeout.
- **Agent's role:** the agent wrote the HTTP client, the strict-JSON prompt and the fence-stripping parser. I added the id validation, the retry budget, and the rule that `explain` cannot return an error.
- **Commits:** `8d9d21f` (client, retry, fallback), `fc6f13b` (agents never fail to the UI), `f54e827` (fallback asserted with no LLM configured), `fb594c0` (envelope unwrapped, so a real model reply is used)
- **Looking back:** same. A per-skill cache and a "retry this answer" button would be the next step.

---

### D6. No key, no `.env`: `LLM_BASE_URL` points at a local OpenAI-compatible server

- **When:** day 1
- **Area:** tooling
- **Context:** the rules say never keep a secret, and the demo must work offline.
- **Options considered:** an OpenAI cloud key in `.env`; a local LM Studio server; no LLM at all.
- **Choice:** `LLM_BASE_URL`/`LLM_MODEL`/`LLM_API_KEY` read from the environment, key optional, and the service is fully functional with no LLM configured.
- **Why:** nothing secret is committed, the demo runs offline, and killing the local server is the deterministic way to show the degraded path in the video. Trade-off: a local model is weaker than a cloud model, so the LLM answers are plainer.
- **Agent's role:** the agent proposed committing a `.env` with the key in it and documenting
  that in the README. I refused: the rules ban committed secrets, so the key stays in the shell
  and `.env` is gitignored with a committed template. See D7.
- **Commits:** `5c1fedf` (config table in the README), `8d9d21f` (env-only config, key optional)
- **Looking back:** same.

### D7. Configuration comes from `.env` at the repo root, with the shell overriding it

- **When:** day 1
- **Area:** configuration
- **Context:** D6 left every knob as an environment variable, which is painful on Windows: the
  demo needs eight variables set per run, and anyone cloning the repo has to guess them. The
  rules ban committed `.env` values.
- **Options considered:** a committed `.env` (fast, and a rule breach); command-line flags;
  `.env` gitignored with a committed `.env.example` template.
- **Choice:** `Settings::load()` finds `.env` by walking up from the working directory, parses
  it with `dotenvy` **without** writing into the process environment, and lets a shell variable
  override any key for a single run. `.env.example` is committed with no secret; `.env` is
  gitignored.
- **Why:** one file sets up the device, a single run can override one key, and the health
  endpoint reports which source each value came from — visible proof that nothing is
  hard-coded. Reading the file with `from_filename_iter` is what keeps that report honest:
  `dotenvy::dotenv()` injects the file into the environment, so `source()` would have reported
  every file value as coming from the shell.
- **Agent's role:** the agent wrote `config.rs` and wired it into the store, the router and the
  agent layer. It first used `dotenvy::dotenv()`, which made the source report wrong; I caught
  that on the health endpoint, and the parent-walk is the agent's fix.
- **Commits:** `81d16e5` (config module, `.env.example`, health source)
- **Looking back:** same. A committed `.env` would have made the run guide one line shorter, and
  it is the kind of shortcut I am not allowed to take.

### D8. The demo UI is plain HTML/CSS/JS, served by the Rust binary

- **When:** day 1
- **Area:** interface
- **Context:** the video must show the five capabilities on screen, and running the demo
  currently costs two commands (`npm run build`, then `cargo run`). The demo layer must stay
  thin: no UI library, no state library, no HTTP client library.
- **Options considered:** keep only the Vue app; a server-rendered template in Rust; a plain
  `html/` folder served from the same port by setting `UI_DIST=../html`.
- **Choice:** `html/` — one `index.html`, one stylesheet, three JS files (`api.js`,
  `content.js`, `app.js`), no framework and no build step, served by the same binary.
- **Why:** same-origin serving means no CORS and one process; "run it locally" becomes one
  command with no Node. The UI calls only `contract.md` endpoints — the study kit (videos,
  movies, articles, two Spotify playlist embeds keyed to skill ids) is curated static data,
  not an invented endpoint, and the prefill demo data runs existing endpoints (create user,
  PUT skills, PUT goal), not a special route. Trade-off: two interfaces in the repo; `html/`
  is the demo layer, `frontend/` stays the full interface.
- **Agent's role:** the agent wrote the UI against `contract.md` and verified by driving the
  API that every fetch reaches a contract endpoint. The agent also fetched the Spotify
  playlist pages to confirm the embed ids are live; the human set the rule that the UI
  invents no endpoint.
- **Commits:** `c296085` (html UI, run guide, `.env.example`, this entry)
- **Looking back:** same. A headless test driving the HTML UI through the five capabilities
  would close the gap the Vue app has (see "Anything else").

## Anything else

- `blocked_by` and `prerequisite_of` are skill ids resolved to names in the UI; the graph is the only source of that vocabulary.
- Known limitation: goal presets are hand-written with levels I picked. They are plausible, not measured.
- Shortcut taken: the Rust tests cover the graph, the store, the fallback, and the full five-capability flow. There is no end-to-end test of the Vue app.
- The five-day window was one day. The extensions list is what I would build next.
