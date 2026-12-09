# Work log

Decisions that shaped the solution, and why. Commit hashes are left open: this project has not been committed to git yet. When committing, add a `Decision: Dn` trailer as the last line of each commit message (see the starter instructions) and fill in the **Commits** lines.

## About your build

| | |
|---|---|
| Stack you built in | Rust (axum 0.7, tokio, sqlx/SQLite, reqwest) backend; Vue 3 (`<script setup>`, Vite, Pinia, vue-router) frontend |
| Interface (API, CLI, UI, other) | JSON API under `/api` plus a Vue single-page UI served by the backend |
| Coding agent(s) and model(s) | Claude Code (Claude Sonnet 5.5) |
| LLM used in the agent feature | Any OpenAI-compatible server (or Anthropic), set in `.env` (`AI_PROVIDER`, `AI_BASE_URL`, `AI_MODEL`, `AI_API_KEY`); configured with `gpt-5.6-terra`. Rule-based fallback when no key or the call fails |
| Extensions built, if any | Movies, videos (embedded player), Spotify playlists by goal theme, articles, people to follow, user/skill management, vertical/horizontal move flow, "Who do you want to become?", careers outside tech, AI-curated fresh content, demo data |

## Decisions

### D1. SQLite with runtime queries and an embedded seed

- **When:** 9 Dec
- **Area:** architecture, data
- **Context:** all demo data had to come from the API and live in a database; the project must run with one command.
- **Options considered:** Postgres with compile-time-checked queries; SQLite with runtime queries; JSON files.
- **Choice:** SQLite (single file, WAL) through sqlx runtime queries; migrations and seed JSON compiled into the binary and applied on start.
- **Why:** zero setup and no database needed at compile time. Trade-off: no compile-time SQL checking, so API tests cover the queries.
- **Agent's role:** the agent wrote schema, seed and queries; I asked that everything shown in the demo come from the API. Reset-demo and a user-aggregate load/save were added after tests exposed state carry-over.
- **Commits:** _fill in_
- **Looking back:** same choice. Postgres only if several writers were needed.

### D2. Planner as pure functions, ported exactly from the JS demo

- **When:** 9 Dec
- **Area:** architecture, testing
- **Context:** gaps, learning path, hours, what-if previews and the change log must stay identical to the demo that was already reviewed.
- **Options considered:** rewrite the logic idiomatically; port function by function and pin the numbers.
- **Choice:** pure functions over a catalog and a user, with a test that checks Rust results against numbers produced by the JS engine.
- **Why:** previews and real changes share the same helpers, so "preview" can never differ from "apply". Trade-off: some JS quirks were kept.
- **Agent's role:** the agent ported the engine and wrote parity tests. Testing found that "reset to template" dropped finished steps (also in the demo); fixed in the planner.
- **Commits:** _fill in_
- **Looking back:** same choice.

### D3. Agent: validate model output, retry once, fall back to rules, label the source

- **When:** 9 Dec
- **Area:** agent setup
- **Context:** the agent feature must show LLM use and what happens when the call fails.
- **Options considered:** show an error; fall back silently; fall back visibly.
- **Choice:** timeout or bad answer → one retry → deterministic keyword rules. Every response carries `source: model|fallback` and the reason, and the UI says which one answered. Model output is validated (known goal ids, skill ids, level ranges). Plan numbers always come from the planner, never the model.
- **Why:** the flow never blocks and the user always knows what produced an answer. Trade-off: two code paths to keep consistent.
- **Agent's role:** the agent built both paths. I reported real failures from my own model (HTTP 400 with newer models; "no reasons" answers); fixes dropped `temperature`/`max_tokens`, retry without `response_format`, and made parsing tolerant of wrapped or reason-less answers.
- **Commits:** _fill in_
- **Looking back:** I would log the model's answer shape (keys only) from the start.

### D4. Secrets stay in `.env`, on the server only

- **When:** 9 Dec
- **Area:** security
- **Context:** the starter forbids keys or `.env` values in the repo, logs or stored data.
- **Options considered:** key in the frontend; key in the database; key only in the backend environment.
- **Choice:** the key is read by the backend only; `.env` is git-ignored and ships with an empty key plus `.env.example`; the config type redacts the key in `Debug`; the key is never returned by the API or stored. Provider error text is shown only after redacting the key and truncating.
- **Why:** nothing secret can leak through logs, responses or the database; tests check this against a mock server that echoes the key in an error.
- **Agent's role:** the agent implemented and tested it; I supplied the model settings in `.env` myself.
- **Commits:** _fill in_
- **Looking back:** same choice.

### D5. YouTube: verified ids and an embedded click-to-play player

- **When:** 9 Dec
- **Area:** interface, data
- **Context:** video links had to be relevant, link directly to the video and show a real preview.
- **Options considered:** trust ids from the model; use the YouTube Data API (needs another key); verified seed ids plus a best-effort resolver.
- **Choice:** seeded videos have verified ids; for AI-proposed videos the model gives only a search query, and the backend resolves it to a real, embeddable video (oEmbed check), caches the result and falls back to a labelled "Search on YouTube" card. Cards show the video's own thumbnail, a direct watch link and a privacy-friendly embed on click.
- **Why:** model-invented ids are often wrong; no extra key. Trade-off: the resolver depends on YouTube's public pages.
- **Agent's role:** the agent built it and tested against a fake YouTube server; it could not reach YouTube from its sandbox.
- **Commits:** _fill in_
- **Looking back:** I would add the official API as an optional upgrade.

### D6. Spotify playlists chosen by goal theme and health-checked

- **When:** 9 Dec
- **Area:** interface, data
- **Context:** playlists should match the goal (a cook should not get coding music), and one id turned out not to exist ("not found" on the Practice mood).
- **Options considered:** one fixed list; theme and mood mapped in the database; ask the model for playlists.
- **Choice:** `playlists` and `playlist_themes` tables map theme and mood to playlists. Every id is checked against Spotify's public oEmbed (cached) and missing ones are hidden; the broken id was replaced with Lofi Beats.
- **Why:** stale ids degrade quietly. Trade-off: one network check per week per playlist.
- **Agent's role:** the agent first wrote an id from memory that was wrong; I reported it and it added the check.
- **Commits:** _fill in_
- **Looking back:** validate every seed id when writing it, not later.

### D7. Any profession is in scope, including outside tech

- **When:** 9 Dec
- **Area:** agent setup
- **Context:** the agent answered career wishes outside tech with "not technical" or out of scope.
- **Options considered:** keep tech-only; curated blueprints only; route every career wish to a planner that can build a plan for any profession.
- **Choice:** broader intent detection (also from the coach chat), a prompt that forbids refusing, and three outcomes: curated blueprint (cook, photographer, teacher, writer), AI-drafted plan (8–12 skills, career ladder, capstone, videos, films, music theme), or a labelled generic starter plan when no AI is available. Every plan is editable before the path is created.
- **Why:** the demo question is "who do you want to become?", not "which tech role?". Trade-off: AI-drafted skills are not curated.
- **Agent's role:** the agent diagnosed the routing gap from my report and added tests for tech and non-tech phrasings.
- **Commits:** _fill in_
- **Looking back:** same choice.

### D8. Fresh content: the model proposes, the backend verifies, the database stores

- **When:** 9 Dec
- **Area:** data, agent setup
- **Context:** some recommended videos were years old (a 2013 testing talk); I wanted fresher videos, articles, films and playlists for every role, found through the LLM and saved.
- **Options considered:** hand-update the seed; let the model's links through; verify each item before saving.
- **Choice:** per goal, one LLM call proposes content. Videos must resolve to a real video whose publish date (read from YouTube) is inside a freshness window (default 3 years; classic talks marked evergreen); article links must load; playlists must exist; failures are dropped or become labelled search links. Results are stored per goal and refreshed in the background (automatically after a TTL, or by button). A failed run keeps the old content.
- **Why:** quality control without trusting model output. Trade-off: extra HTTP checks and one LLM call per role.
- **Agent's role:** I set the requirement; the agent designed the pipeline and tested it with fake YouTube, Spotify and model servers.
- **Commits:** _fill in_
- **Looking back:** I would also store a source and checked-at date per item.

### D9. People to follow: curated lists plus AI picks with link checks

- **When:** 9 Dec
- **Area:** data, interface
- **Context:** each goal should show 3–5 influencer links specific to it.
- **Options considered:** AI only; curated only; curated plus AI.
- **Choice:** curated lists per track and per curated career, AI-found people first (their profile link must load, otherwise a search link), and search cards instead of unrelated tech creators when nothing fits.
- **Why:** works without a key and stays relevant for non-tech goals. Trade-off: curated handles were written from memory and are not re-checked unless the AI refresh runs.
- **Agent's role:** the agent built it. An early version padded non-tech goals with generic tech creators; the agent spotted this while checking its own output for a cook and a plumber goal and fixed it.
- **Commits:** _fill in_
- **Looking back:** verify the curated handles with a script.

## Anything else

- Tests: 38 Rust tests (planner, agent, parsers, API) and browser end-to-end checks, using mock model, YouTube and Spotify servers.
- Not verified against live OpenAI, YouTube or Spotify from the build environment; this needs a key and network access.
- Shortcut: no git history was created while building; the decision-to-commit links above are still to be filled in.
