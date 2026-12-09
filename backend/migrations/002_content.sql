-- Fresh content discovered by the AI agent and verified by the backend (videos resolved + dated, links checked, playlists validated).
CREATE TABLE IF NOT EXISTS goal_content (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  goal_key TEXT NOT NULL,              -- template goal id, or 'custom:<slug>' for generated careers
  kind TEXT NOT NULL,                  -- video | article | movie | playlist
  uniq TEXT NOT NULL,                  -- youtube id / url / title+year / spotify id / search query
  data TEXT NOT NULL,                  -- JSON payload shown by the UI
  published TEXT,                      -- YYYY-MM-DD (videos, when known)
  source TEXT NOT NULL DEFAULT 'ai',
  created_at INTEGER NOT NULL,
  UNIQUE (goal_key, kind, uniq)
);
CREATE INDEX IF NOT EXISTS goal_content_key ON goal_content(goal_key, kind);
-- One row per enrichment run: lets the UI show status and lets the server refresh content after a TTL.
CREATE TABLE IF NOT EXISTS content_runs (
  goal_key TEXT PRIMARY KEY, title TEXT NOT NULL DEFAULT '', status TEXT NOT NULL,   -- running | done | failed
  model TEXT, error TEXT, counts TEXT NOT NULL DEFAULT '{}', started_at INTEGER NOT NULL, finished_at INTEGER
);
-- Publish dates read from YouTube watch pages (NULL = looked, not found). Used to hide outdated videos.
CREATE TABLE IF NOT EXISTS video_dates (youtube_id TEXT PRIMARY KEY, published TEXT, checked_at INTEGER NOT NULL);
-- People worth following (creators, newsletters, podcasts), per track/theme. AI-found ones live in goal_content (kind = influencer).
CREATE TABLE IF NOT EXISTS influencers (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, platform TEXT NOT NULL, url TEXT NOT NULL UNIQUE,
  why TEXT NOT NULL DEFAULT '', tags TEXT NOT NULL DEFAULT '[]'
);
-- Result of checking each playlist id against Spotify's public oEmbed endpoint (ok = 0 hides it from the UI until re-checked).
CREATE TABLE IF NOT EXISTS playlist_status (playlist_id TEXT PRIMARY KEY, ok INTEGER NOT NULL, checked_at INTEGER NOT NULL);
