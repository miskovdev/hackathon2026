# API contract (frontend <-> Rust backend)

Base URL: `http://localhost:8080`. All endpoints under `/api`. JSON only. Errors are
returned as `{ "error": { "code": string, "message": string } }` with a 4xx/5xx status.

Every LLM-backed response carries `"source"` (`"llm"` | `"fallback"`) and `"degraded"`
(bool) so the UI can show a banner when the model call failed.

## Skill graph

`GET /api/skills`

```json
[{ "id": 92, "name": "SQL", "parent_id": null }]
```

## Roles (goal presets)

`GET /api/roles`

```json
[{ "id": 1, "name": "Senior Backend Engineer", "description": "...",
   "required_skills": [{ "skill_id": 92, "name": "SQL", "required_level": 3 }] }]
```

## User profile

`POST /api/users` body `{ "name": "Ada", "goal": { "kind": "role" | "project" | "stack", "label": "Senior Backend Engineer", "free_text": "..." } }`
→ `201` with the user object.

```json
{ "id": 1, "name": "Ada",
  "goal": { "kind": "role", "label": "Senior Backend Engineer", "free_text": "" },
  "skills": [{ "skill_id": 10, "name": "Vue.js", "level": 2, "years_experience": 1.5 }] }
```

`GET /api/users` → list of user objects. `GET /api/users/{id}` → one user object.

`PUT /api/users/{id}/skills` body `{ "skill_id": 10, "level": 3, "years_experience": 2 }`
→ the user object. `DELETE /api/users/{id}/skills/{skillId}` → the user object.

`PUT /api/users/{id}/goal` body `{ "kind": "role", "label": "Senior Backend Engineer", "free_text": "" }`
→ the user object.

`POST /api/users/{id}/extras` body `{ "skill_id": 26, "level": 3 }` adds a skill the user
wants on top of the goal. `DELETE /api/users/{id}/extras/{skillId}` removes it.

## Gap analysis

`POST /api/users/{id}/gap`

```json
{ "goal": "Senior Backend Engineer",
  "missing": [{ "skill_id": 14, "name": "PostgreSQL", "required_level": 3,
                "current_level": 0, "reason": "required by role", "prerequisite_of": 92 }],
  "insufficient": [{ "skill_id": 92, "name": "SQL", "required_level": 3,
                     "current_level": 2 }],
  "covered": [{ "skill_id": 7, "name": "JavaScript", "current_level": 4 }] }
```

## Learning path

`POST /api/users/{id}/path` → recomputes and persists the path.

```json
{ "path": { "id": 3, "user_id": 1, "goal_snapshot": "Senior Backend Engineer" },
  "changes": { "newly_active": [], "newly_blocked": [], "added_steps": [],
              "removed_steps": [], "invalidated_steps": [] },
  "steps": [{ "id": 12, "position": 1, "skill_id": 92, "name": "SQL",
              "target_level": 3, "status": "active",
              "blocked_by": [], "reason": "prerequisite of PostgreSQL" }] }
```

`changes` is the diff against the path the user had before this recomputation, so adding an
extra skill, removing a required skill, or changing the goal shows what moved.

`status` is `"pending" | "active" | "done" | "blocked"`.

`POST /api/users/{id}/steps/{stepId}/complete` → progress check, then recompute.

```json
{ "path_id": 3, "completed_step_id": 12,
  "changes": { "newly_active": [15], "newly_blocked": [], "added_steps": [18],
               "removed_steps": [], "invalidated_steps": [] },
  "steps": [ ... full list as in POST /path ... ] }
```

## Agent feature

`POST /api/agent/explain` body `{ "user_id": 1, "skill_id": 92, "step_id": 12 }`

```json
{ "skill_id": 92, "source": "llm", "degraded": false,
  "summary": "Why SQL matters for this goal",
  "focus": ["joins", "indexes"],
  "resources": [{ "title": "PostgreSQL tutorial", "kind": "docs", "url": "..." }],
  "exercise": "Build a query that joins ...",
  "note": "Used graph fallback because the model call timed out" }
```

`POST /api/agent/goal` body `{ "text": "I want to become a data engineer" }`

```json
{ "source": "llm", "degraded": false, "label": "Data Engineer",
  "skills": [{ "skill_id": 179, "name": "Data Engineering", "confidence": 0.9 }] }
```

If the LLM call fails the backend returns `source: "fallback"`, `degraded: true` and a
deterministic result, never an error — the UI must show it as degraded, not broken.
