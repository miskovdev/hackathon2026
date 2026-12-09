-- Waypoint schema. Reference data (skills, goals, content, playlists, careers) is seeded from
-- backend/seed/*.json on first start; user data is created by the API.
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS app_config (key TEXT PRIMARY KEY, value TEXT NOT NULL);   -- JSON: tracks, levels, moods, phases, directions

CREATE TABLE IF NOT EXISTS skills (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, parent_id INTEGER REFERENCES skills(id), is_custom INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX IF NOT EXISTS skills_custom_name ON skills(lower(name)) WHERE is_custom = 1;

CREATE TABLE IF NOT EXISTS goals (
  id TEXT PRIMARY KEY, kind TEXT NOT NULL, title TEXT NOT NULL, track TEXT, seniority INTEGER NOT NULL DEFAULT 1,
  ladder TEXT, blurb TEXT NOT NULL DEFAULT '', capstone TEXT NOT NULL DEFAULT '', theme TEXT NOT NULL DEFAULT 'focus',
  keywords TEXT NOT NULL DEFAULT '[]'
);
CREATE TABLE IF NOT EXISTS goal_skills (
  goal_id TEXT NOT NULL REFERENCES goals(id) ON DELETE CASCADE, skill_id INTEGER NOT NULL, level INTEGER NOT NULL,
  PRIMARY KEY (goal_id, skill_id)
);

CREATE TABLE IF NOT EXISTS users (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, role_id TEXT, years INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS user_skills (
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, skill_id INTEGER NOT NULL,
  level INTEGER NOT NULL, years INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (user_id, skill_id)
);
CREATE TABLE IF NOT EXISTS user_goals (
  user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE, kind TEXT NOT NULL, template_id TEXT, title TEXT NOT NULL,
  direction TEXT NOT NULL, track TEXT, from_role TEXT, pace INTEGER NOT NULL DEFAULT 6, created_at INTEGER NOT NULL,
  capstone TEXT, theme TEXT NOT NULL DEFAULT 'focus', content TEXT
);
CREATE TABLE IF NOT EXISTS user_goal_targets (
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, skill_id INTEGER NOT NULL,
  level INTEGER NOT NULL, baseline INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (user_id, skill_id)
);
CREATE TABLE IF NOT EXISTS step_done (
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, step_id TEXT NOT NULL,
  at INTEGER NOT NULL, hours INTEGER NOT NULL, label TEXT NOT NULL, PRIMARY KEY (user_id, step_id)
);
CREATE TABLE IF NOT EXISTS plan_changes (
  id INTEGER PRIMARY KEY AUTOINCREMENT, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  at INTEGER NOT NULL, label TEXT NOT NULL, summary TEXT NOT NULL, added TEXT NOT NULL DEFAULT '[]', removed TEXT NOT NULL DEFAULT '[]'
);

CREATE TABLE IF NOT EXISTS movies (
  id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, year INTEGER, kind TEXT NOT NULL, why TEXT NOT NULL, tags TEXT NOT NULL DEFAULT '[]'
);
CREATE TABLE IF NOT EXISTS videos (
  id INTEGER PRIMARY KEY AUTOINCREMENT, youtube_id TEXT NOT NULL UNIQUE, title TEXT NOT NULL, channel TEXT NOT NULL DEFAULT '',
  kind TEXT NOT NULL, tags TEXT NOT NULL DEFAULT '[]', skills TEXT NOT NULL DEFAULT '[]'
);
CREATE TABLE IF NOT EXISTS articles (
  id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, source TEXT NOT NULL, url TEXT NOT NULL, why TEXT NOT NULL,
  tags TEXT NOT NULL DEFAULT '[]', skills TEXT NOT NULL DEFAULT '[]'
);
CREATE TABLE IF NOT EXISTS playlists (id TEXT PRIMARY KEY, name TEXT NOT NULL, blurb TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS playlist_themes (
  theme TEXT NOT NULL, mood TEXT NOT NULL, playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
  position INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (theme, mood, playlist_id)
);
CREATE TABLE IF NOT EXISTS careers (          -- curated blueprints for goals outside tech ("I want to become a cook")
  id TEXT PRIMARY KEY, title TEXT NOT NULL, theme TEXT NOT NULL, capstone TEXT NOT NULL,
  keywords TEXT NOT NULL DEFAULT '[]', skills TEXT NOT NULL DEFAULT '[]', content TEXT NOT NULL DEFAULT '{}'
);
-- Best-effort cache for YouTube lookups (query -> verified video id). Holds no secrets.
CREATE TABLE IF NOT EXISTS video_cache (
  key TEXT PRIMARY KEY, youtube_id TEXT, title TEXT, channel TEXT, created_at INTEGER NOT NULL
);
