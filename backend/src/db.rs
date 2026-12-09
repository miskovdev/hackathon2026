//! Persistence: SQLite schema, seeding from backend/seed/*.json, and load/save of catalog + users.
use crate::engine;
use crate::model::*;
use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
    Pool, Row, Sqlite,
};
use std::{collections::BTreeMap, str::FromStr};

pub type Db = Pool<Sqlite>;

const SKILLS: &str = include_str!("../seed/skills.json");
const GOALS: &str = include_str!("../seed/goals.json");
const CONTENT: &str = include_str!("../seed/content.json");
const INFLUENCERS: &str = include_str!("../seed/influencers.json");
const PLAYLISTS: &str = include_str!("../seed/playlists.json");
const CAREERS: &str = include_str!("../seed/careers.json");
const DEMO_USERS: &str = include_str!("../seed/demo_users.json");

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub async fn connect(url: &str) -> Result<Db> {
    let mem = url.contains(":memory:");
    let mut opts = SqliteConnectOptions::from_str(url).context("invalid DATABASE_URL")?.create_if_missing(true).foreign_keys(true);
    if !mem { opts = opts.journal_mode(SqliteJournalMode::Wal); }
    Ok(SqlitePoolOptions::new().max_connections(if mem { 1 } else { 5 }).connect_with(opts).await?)
}

pub async fn migrate(pool: &Db) -> Result<()> {
    sqlx::raw_sql(include_str!("../migrations/001_init.sql")).execute(pool).await?;
    sqlx::raw_sql(include_str!("../migrations/002_content.sql")).execute(pool).await?;
    Ok(())
}

async fn meta_get(pool: &Db, key: &str) -> Result<Option<String>> {
    Ok(sqlx::query("SELECT value FROM meta WHERE key = ?").bind(key).fetch_optional(pool).await?.map(|r| r.get::<String, _>("value")))
}
async fn meta_set(pool: &Db, key: &str, value: &str) -> Result<()> {
    sqlx::query("INSERT INTO meta(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value").bind(key).bind(value).execute(pool).await?;
    Ok(())
}

fn tags(s: &str) -> Vec<String> { serde_json::from_str(s).unwrap_or_default() }

/// Seeds reference data (once) and the demo users (once).
pub async fn seed(pool: &Db) -> Result<()> {
    if meta_get(pool, "reference_seeded").await?.is_none() {
        seed_reference(pool).await.context("seeding reference data")?;
        meta_set(pool, "reference_seeded", "1").await?;
    }
    if meta_get(pool, "content_v2").await?.is_none() {
        // databases created before the freshness work: mark classic videos as evergreen (everything else is age-checked)
        let c: Value = serde_json::from_str(CONTENT)?;
        for v in c["videos"].as_array().unwrap_or(&vec![]) {
            sqlx::query("UPDATE videos SET tags=? WHERE youtube_id=?").bind(v["tags"].to_string()).bind(v["youtube_id"].as_str()).execute(pool).await?;
        }
        meta_set(pool, "content_v2", "1").await?;
    }
    if meta_get(pool, "influencers_v1").await?.is_none() {
        let list: Vec<Value> = serde_json::from_str(INFLUENCERS)?;
        for i in &list {
            sqlx::query("INSERT OR IGNORE INTO influencers(name,platform,url,why,tags) VALUES(?,?,?,?,?)")
                .bind(i["name"].as_str()).bind(i["platform"].as_str()).bind(i["url"].as_str()).bind(i["why"].as_str().unwrap_or("")).bind(i["tags"].to_string()).execute(pool).await?;
        }
        meta_set(pool, "influencers_v1", "1").await?;
    }
    if meta_get(pool, "playlists_v2").await?.is_none() {
        // "Productive Morning" pointed at a playlist id that does not exist ("not found" in the Practice mood): swap in Lofi Beats
        let mut tx = pool.begin().await?;
        sqlx::query("INSERT OR IGNORE INTO playlists(id,name,blurb) VALUES('37i9dQZF1DWWQRwui0ExPn','Lofi Beats','Mellow lo-fi beats for steady practice and repetition.')").execute(&mut *tx).await?;
        sqlx::query("UPDATE OR IGNORE playlist_themes SET playlist_id='37i9dQZF1DWWQRwui0ExPn' WHERE playlist_id='37i9dQZF1DX6T5dWVv97mp'").execute(&mut *tx).await?;
        sqlx::query("DELETE FROM playlists WHERE id='37i9dQZF1DX6T5dWVv97mp'").execute(&mut *tx).await?;
        tx.commit().await?;
        meta_set(pool, "playlists_v2", "1").await?;
    }
    if meta_get(pool, "demo_users_seeded").await?.is_none() {
        seed_demo_users(pool).await.context("seeding demo users")?;
        meta_set(pool, "demo_users_seeded", "1").await?;
    }
    Ok(())
}

async fn seed_reference(pool: &Db) -> Result<()> {
    let mut tx = pool.begin().await?;
    let skills: Vec<Value> = serde_json::from_str(SKILLS)?;
    // parents first is not required: foreign keys are checked at commit time for deferred constraints only,
    // so insert without parent, then set parents.
    for s in &skills {
        sqlx::query("INSERT INTO skills(id,name,parent_id,is_custom) VALUES(?,?,NULL,0)").bind(s["id"].as_i64()).bind(s["name"].as_str()).execute(&mut *tx).await?;
    }
    for s in &skills {
        if let Some(p) = s["parent_id"].as_i64() {
            sqlx::query("UPDATE skills SET parent_id=? WHERE id=?").bind(p).bind(s["id"].as_i64()).execute(&mut *tx).await?;
        }
    }
    let goals: Vec<GoalTpl> = serde_json::from_str(GOALS)?;
    for g in &goals {
        sqlx::query("INSERT INTO goals(id,kind,title,track,seniority,ladder,blurb,capstone,theme,keywords) VALUES(?,?,?,?,?,?,?,?,?,?)")
            .bind(&g.id).bind(&g.kind).bind(&g.title).bind(&g.track).bind(g.rank).bind(&g.ladder).bind(&g.blurb).bind(&g.capstone).bind(&g.theme)
            .bind(serde_json::to_string(&g.keywords)?).execute(&mut *tx).await?;
        for (sid, lv) in &g.skills {
            sqlx::query("INSERT INTO goal_skills(goal_id,skill_id,level) VALUES(?,?,?)").bind(&g.id).bind(sid).bind(lv).execute(&mut *tx).await?;
        }
    }
    let content: Value = serde_json::from_str(CONTENT)?;
    for m in content["movies"].as_array().unwrap_or(&vec![]) {
        sqlx::query("INSERT INTO movies(title,year,kind,why,tags) VALUES(?,?,?,?,?)")
            .bind(m["title"].as_str()).bind(m["year"].as_i64()).bind(m["kind"].as_str()).bind(m["why"].as_str()).bind(m["tags"].to_string()).execute(&mut *tx).await?;
    }
    for v in content["videos"].as_array().unwrap_or(&vec![]) {
        sqlx::query("INSERT INTO videos(youtube_id,title,channel,kind,tags,skills) VALUES(?,?,?,?,?,?)")
            .bind(v["youtube_id"].as_str()).bind(v["title"].as_str()).bind(v["channel"].as_str().unwrap_or("")).bind(v["kind"].as_str())
            .bind(v["tags"].to_string()).bind(v["skills"].to_string()).execute(&mut *tx).await?;
    }
    for a in content["articles"].as_array().unwrap_or(&vec![]) {
        sqlx::query("INSERT INTO articles(title,source,url,why,tags,skills) VALUES(?,?,?,?,?,?)")
            .bind(a["title"].as_str()).bind(a["source"].as_str()).bind(a["url"].as_str()).bind(a["why"].as_str())
            .bind(a["tags"].to_string()).bind(a["skills"].to_string()).execute(&mut *tx).await?;
    }
    let pl: Value = serde_json::from_str(PLAYLISTS)?;
    for p in pl["playlists"].as_array().unwrap_or(&vec![]) {
        sqlx::query("INSERT INTO playlists(id,name,blurb) VALUES(?,?,?)").bind(p["id"].as_str()).bind(p["name"].as_str()).bind(p["blurb"].as_str().unwrap_or("")).execute(&mut *tx).await?;
    }
    if let Some(themes) = pl["themes"].as_object() {
        for (theme, list) in themes {
            for (i, e) in list.as_array().unwrap_or(&vec![]).iter().enumerate() {
                sqlx::query("INSERT OR IGNORE INTO playlist_themes(theme,mood,playlist_id,position) VALUES(?,?,?,?)")
                    .bind(theme).bind(e[1].as_str()).bind(e[0].as_str()).bind(i as i64).execute(&mut *tx).await?;
            }
        }
    }
    let careers: Vec<Value> = serde_json::from_str(CAREERS)?;
    for c in &careers {
        sqlx::query("INSERT INTO careers(id,title,theme,capstone,keywords,skills,content) VALUES(?,?,?,?,?,?,?)")
            .bind(c["id"].as_str()).bind(c["title"].as_str()).bind(c["theme"].as_str()).bind(c["capstone"].as_str())
            .bind(c["keywords"].to_string()).bind(c["skills"].to_string()).bind(c["content"].to_string()).execute(&mut *tx).await?;
    }
    let cfg = json!({
        "tracks": {
            "backend": {"label": "Backend", "color": "#4f46e5"}, "frontend": {"label": "Frontend", "color": "#0891b2"},
            "ai": {"label": "AI & ML", "color": "#c026d3"}, "devops": {"label": "DevOps & Platform", "color": "#ea580c"},
            "data": {"label": "Data", "color": "#059669"}, "mobile": {"label": "Mobile", "color": "#db2777"},
            "qa": {"label": "Quality", "color": "#ca8a04"}, "lead": {"label": "Leadership", "color": "#475569"}
        },
        "levels": ["None", "Aware", "Beginner", "Working", "Advanced", "Expert"],
        "moods": {"learn": "Learn", "build": "Build", "practice": "Practice", "review": "Review"},
        "phases": {
            "1": {"name": "Orient & learn the fundamentals", "hint": "Levels 1–2 · build the mental model"},
            "2": {"name": "Apply on real work", "hint": "Level 3 · learn by shipping something small"},
            "3": {"name": "Go production-grade", "hint": "Levels 4–5 · reliability, depth and leading others"},
            "4": {"name": "Capstone", "hint": "Prove it end to end"}
        },
        "directions": {
            "vertical": {"label": "Vertical · grow up", "icon": "up"}, "horizontal": {"label": "Horizontal · switch track", "icon": "swap"},
            "newstack": {"label": "New stack", "icon": "refresh"}, "project": {"label": "Project", "icon": "flag"}, "custom": {"label": "Custom goal", "icon": "target"}
        }
    });
    for (k, v) in cfg.as_object().unwrap() {
        sqlx::query("INSERT INTO app_config(key,value) VALUES(?,?)").bind(k).bind(v.to_string()).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn seed_demo_users(pool: &Db) -> Result<()> {
    let cat = load_catalog(pool).await?;
    let now = now_ms();
    let demo: Vec<Value> = serde_json::from_str(DEMO_USERS)?;
    for d in demo {
        let mut u = engine::new_user(&cat, d["id"].as_str().unwrap().into(), d["name"].as_str().unwrap().into(), d["role_id"].as_str().map(String::from), d["years"].as_i64().unwrap_or(0), false);
        for s in d["skills"].as_array().unwrap_or(&vec![]) { engine::set_skill(&mut u, s[0].as_i64().unwrap(), s[1].as_i64(), s[2].as_i64()); }
        let g = &d["goal"];
        let tpl = cat.goal(g["template_id"].as_str().unwrap()).context("unknown demo goal template")?.clone();
        engine::apply_goal(&cat, &mut u, now, &GoalInput {
            kind: Some(tpl.kind.clone()), template_id: Some(tpl.id.clone()), title: tpl.title.clone(), direction: g["direction"].as_str().map(String::from),
            track: tpl.track.clone(), targets: tpl.skills.clone(), pace: g["pace"].as_i64(), capstone: None, theme: None, content: None,
        });
        // progress is produced by really completing steps through the engine, so every number is consistent
        for s in d["done"].as_array().unwrap_or(&vec![]) {
            engine::toggle_step(&cat, &mut u, now, s[0].as_str().unwrap(), now - s[1].as_i64().unwrap() * engine::DAY);
        }
        if let Some(ch) = d["changes"].as_array() {
            u.changes = ch.iter().map(|c| Change {
                at: now - c["daysAgo"].as_i64().unwrap_or(0) * engine::DAY, label: c["label"].as_str().unwrap_or("").into(), summary: c["summary"].as_str().unwrap_or("").into(),
                added: serde_json::from_value(c["added"].clone()).unwrap_or_default(), removed: serde_json::from_value(c["removed"].clone()).unwrap_or_default(),
            }).collect();
        }
        save_user(pool, &u, now).await?;
    }
    Ok(())
}

/// Wipe users + custom skills and re-create the demo people (reference data is kept).
pub async fn reset_demo(pool: &Db) -> Result<()> {
    sqlx::query("DELETE FROM users").execute(pool).await?;
    sqlx::query("DELETE FROM skills WHERE is_custom = 1").execute(pool).await?;
    sqlx::query("DELETE FROM video_cache").execute(pool).await?;
    seed_demo_users(pool).await
}

/* ───────── catalog ───────── */
pub async fn config_value(pool: &Db, key: &str) -> Result<Value> {
    let r = sqlx::query("SELECT value FROM app_config WHERE key=?").bind(key).fetch_optional(pool).await?;
    Ok(r.map(|r| serde_json::from_str(&r.get::<String, _>("value")).unwrap_or(Value::Null)).unwrap_or(Value::Null))
}

pub async fn load_catalog(pool: &Db) -> Result<Catalog> {
    let mut c = Catalog::default();
    for r in sqlx::query("SELECT id,name,parent_id,is_custom FROM skills ORDER BY id").fetch_all(pool).await? {
        let id: i64 = r.get("id");
        c.skills.insert(id, Skill { id, name: r.get("name"), parent_id: r.get("parent_id"), custom: r.get::<i64, _>("is_custom") != 0 });
    }
    let mut skills_by_goal: BTreeMap<String, BTreeMap<i64, i64>> = BTreeMap::new();
    for r in sqlx::query("SELECT goal_id,skill_id,level FROM goal_skills").fetch_all(pool).await? {
        skills_by_goal.entry(r.get("goal_id")).or_default().insert(r.get("skill_id"), r.get("level"));
    }
    for r in sqlx::query("SELECT id,kind,title,track,seniority,ladder,blurb,capstone,theme,keywords FROM goals ORDER BY rowid").fetch_all(pool).await? {
        let id: String = r.get("id");
        c.goals.push(GoalTpl {
            kind: r.get("kind"), title: r.get("title"), track: r.get("track"), rank: r.get("seniority"), ladder: r.get("ladder"),
            blurb: r.get("blurb"), capstone: r.get("capstone"), theme: r.get("theme"), keywords: tags(&r.get::<String, _>("keywords")),
            skills: skills_by_goal.remove(&id).unwrap_or_default(), id,
        });
    }
    if let Some(t) = config_value(pool, "tracks").await?.as_object() {
        for (k, v) in t { c.tracks.insert(k.clone(), v["label"].as_str().unwrap_or(k).to_string()); }
    }
    Ok(c)
}

pub async fn add_custom_skill(pool: &Db, name: &str) -> Result<Skill> {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
    if name.is_empty() { anyhow::bail!("empty skill name"); }
    let find = |name: String| async move {
        sqlx::query("SELECT id,name FROM skills WHERE is_custom=1 AND lower(name)=lower(?)").bind(name).fetch_optional(pool).await
    };
    if let Some(r) = find(name.clone()).await? { return Ok(Skill { id: r.get("id"), name: r.get("name"), parent_id: None, custom: true }); }
    // One atomic statement picks the next id, so concurrent requests cannot collide; a lost race on the
    // same name hits the unique index and we simply return the winner's row.
    let ins = sqlx::query("INSERT INTO skills(id,name,parent_id,is_custom) SELECT COALESCE(MAX(id), 90000) + 1, ?, NULL, 1 FROM skills WHERE is_custom = 1").bind(&name).execute(pool).await;
    match ins {
        Ok(_) | Err(_) => {
            let r = find(name.clone()).await?.context("could not create custom skill")?;
            Ok(Skill { id: r.get("id"), name: r.get("name"), parent_id: None, custom: true })
        }
    }
}

/* ───────── users ───────── */
pub async fn list_user_ids(pool: &Db) -> Result<Vec<String>> {
    Ok(sqlx::query("SELECT id FROM users ORDER BY created_at, rowid").fetch_all(pool).await?.into_iter().map(|r| r.get("id")).collect())
}

pub async fn load_user(pool: &Db, id: &str) -> Result<Option<User>> {
    let Some(r) = sqlx::query("SELECT id,name,role_id,years FROM users WHERE id=?").bind(id).fetch_optional(pool).await? else { return Ok(None) };
    let mut u = User { id: r.get("id"), name: r.get("name"), role_id: r.get("role_id"), years: r.get("years"), skills: BTreeMap::new(), goal: None, done: BTreeMap::new(), changes: vec![] };
    for r in sqlx::query("SELECT skill_id,level,years FROM user_skills WHERE user_id=?").bind(id).fetch_all(pool).await? {
        u.skills.insert(r.get("skill_id"), UserSkill { level: r.get("level"), years: r.get("years") });
    }
    if let Some(g) = sqlx::query("SELECT kind,template_id,title,direction,track,from_role,pace,created_at,capstone,theme,content FROM user_goals WHERE user_id=?").bind(id).fetch_optional(pool).await? {
        let (mut targets, mut baseline) = (BTreeMap::new(), BTreeMap::new());
        for t in sqlx::query("SELECT skill_id,level,baseline FROM user_goal_targets WHERE user_id=?").bind(id).fetch_all(pool).await? {
            targets.insert(t.get::<i64, _>("skill_id"), t.get::<i64, _>("level"));
            baseline.insert(t.get::<i64, _>("skill_id"), t.get::<i64, _>("baseline"));
        }
        u.goal = Some(Goal {
            kind: g.get("kind"), template_id: g.get("template_id"), title: g.get("title"), direction: g.get("direction"), track: g.get("track"),
            from_role: g.get("from_role"), targets, baseline, pace: g.get("pace"), created_at: g.get("created_at"), capstone: g.get("capstone"),
            theme: g.get("theme"), content: g.get::<Option<String>, _>("content").and_then(|s| serde_json::from_str(&s).ok()),
        });
    }
    for r in sqlx::query("SELECT step_id,at,hours,label FROM step_done WHERE user_id=?").bind(id).fetch_all(pool).await? {
        u.done.insert(r.get("step_id"), Done { at: r.get("at"), hours: r.get("hours"), label: r.get("label") });
    }
    for r in sqlx::query("SELECT at,label,summary,added,removed FROM plan_changes WHERE user_id=? ORDER BY at DESC, id DESC").bind(id).fetch_all(pool).await? {
        u.changes.push(Change { at: r.get("at"), label: r.get("label"), summary: r.get("summary"), added: tags(&r.get::<String, _>("added")), removed: tags(&r.get::<String, _>("removed")) });
    }
    Ok(Some(u))
}

/// Writes the whole user aggregate in one transaction.
pub async fn save_user(pool: &Db, u: &User, now: i64) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO users(id,name,role_id,years,created_at) VALUES(?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET name=excluded.name, role_id=excluded.role_id, years=excluded.years")
        .bind(&u.id).bind(&u.name).bind(&u.role_id).bind(u.years).bind(now).execute(&mut *tx).await?;
    for t in ["user_skills", "user_goals", "user_goal_targets", "step_done", "plan_changes"] {
        sqlx::query(&format!("DELETE FROM {t} WHERE user_id=?")).bind(&u.id).execute(&mut *tx).await?;
    }
    for (id, s) in &u.skills {
        sqlx::query("INSERT INTO user_skills(user_id,skill_id,level,years) VALUES(?,?,?,?)").bind(&u.id).bind(id).bind(s.level).bind(s.years).execute(&mut *tx).await?;
    }
    if let Some(g) = &u.goal {
        sqlx::query("INSERT INTO user_goals(user_id,kind,template_id,title,direction,track,from_role,pace,created_at,capstone,theme,content) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)")
            .bind(&u.id).bind(&g.kind).bind(&g.template_id).bind(&g.title).bind(&g.direction).bind(&g.track).bind(&g.from_role).bind(g.pace).bind(g.created_at)
            .bind(&g.capstone).bind(&g.theme).bind(g.content.as_ref().map(|v| v.to_string())).execute(&mut *tx).await?;
        for (id, lv) in &g.targets {
            sqlx::query("INSERT INTO user_goal_targets(user_id,skill_id,level,baseline) VALUES(?,?,?,?)").bind(&u.id).bind(id).bind(lv).bind(g.baseline.get(id).copied().unwrap_or(0)).execute(&mut *tx).await?;
        }
    }
    for (step, d) in &u.done {
        sqlx::query("INSERT INTO step_done(user_id,step_id,at,hours,label) VALUES(?,?,?,?,?)").bind(&u.id).bind(step).bind(d.at).bind(d.hours).bind(&d.label).execute(&mut *tx).await?;
    }
    for c in u.changes.iter().rev() {   // oldest first so autoincrement ids follow time
        sqlx::query("INSERT INTO plan_changes(user_id,at,label,summary,added,removed) VALUES(?,?,?,?,?,?)")
            .bind(&u.id).bind(c.at).bind(&c.label).bind(&c.summary).bind(serde_json::to_string(&c.added)?).bind(serde_json::to_string(&c.removed)?).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn delete_user(pool: &Db, id: &str) -> Result<bool> {
    Ok(sqlx::query("DELETE FROM users WHERE id=?").bind(id).execute(pool).await?.rows_affected() > 0)
}

/* ───────── content ───────── */
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieRow { pub title: String, pub year: Option<i64>, pub kind: String, pub why: String, pub tags: Vec<String> }
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoRow { pub youtube_id: String, pub title: String, pub channel: String, pub kind: String, pub tags: Vec<String>, pub skills: Vec<i64>, pub evergreen: bool }
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleRow { pub title: String, pub source: String, pub url: String, pub why: String, pub tags: Vec<String>, pub skills: Vec<i64> }
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistRow { pub id: String, pub name: String, pub blurb: String, pub mood: String }
#[derive(Clone, Debug)]
pub struct Career { pub id: String, pub title: String, pub theme: String, pub capstone: String, pub keywords: Vec<String>, pub skills: Vec<Value>, pub content: Value }

pub async fn movies(pool: &Db) -> Result<Vec<MovieRow>> {
    Ok(sqlx::query("SELECT title,year,kind,why,tags FROM movies ORDER BY id").fetch_all(pool).await?.into_iter()
        .map(|r| MovieRow { title: r.get("title"), year: r.get("year"), kind: r.get("kind"), why: r.get("why"), tags: tags(&r.get::<String, _>("tags")) }).collect())
}
pub async fn videos(pool: &Db) -> Result<Vec<VideoRow>> {
    Ok(sqlx::query("SELECT youtube_id,title,channel,kind,tags,skills FROM videos ORDER BY id").fetch_all(pool).await?.into_iter()
        .map(|r| { let t = tags(&r.get::<String, _>("tags"));
            VideoRow { youtube_id: r.get("youtube_id"), title: r.get("title"), channel: r.get("channel"), kind: r.get("kind"), evergreen: t.iter().any(|x| x == "evergreen"), tags: t,
            skills: serde_json::from_str(&r.get::<String, _>("skills")).unwrap_or_default() } }).collect())
}
pub async fn articles(pool: &Db) -> Result<Vec<ArticleRow>> {
    Ok(sqlx::query("SELECT title,source,url,why,tags,skills FROM articles ORDER BY id").fetch_all(pool).await?.into_iter()
        .map(|r| ArticleRow { title: r.get("title"), source: r.get("source"), url: r.get("url"), why: r.get("why"), tags: tags(&r.get::<String, _>("tags")),
            skills: serde_json::from_str(&r.get::<String, _>("skills")).unwrap_or_default() }).collect())
}
/// Playlists for a goal theme (falls back to the generic "focus" theme).
pub async fn playlists_for_theme(pool: &Db, theme: &str) -> Result<Vec<PlaylistRow>> {
    for t in [theme, "focus"] {
        let rows = sqlx::query("SELECT p.id,p.name,p.blurb,t.mood FROM playlist_themes t JOIN playlists p ON p.id=t.playlist_id WHERE t.theme=? ORDER BY t.position").bind(t).fetch_all(pool).await?;
        if !rows.is_empty() {
            return Ok(rows.into_iter().map(|r| PlaylistRow { id: r.get("id"), name: r.get("name"), blurb: r.get("blurb"), mood: r.get("mood") }).collect());
        }
    }
    Ok(vec![])
}
pub async fn theme_names(pool: &Db) -> Result<Vec<String>> {
    Ok(sqlx::query("SELECT DISTINCT theme FROM playlist_themes ORDER BY theme").fetch_all(pool).await?.into_iter().map(|r| r.get("theme")).collect())
}
pub async fn careers(pool: &Db) -> Result<Vec<Career>> {
    Ok(sqlx::query("SELECT id,title,theme,capstone,keywords,skills,content FROM careers ORDER BY rowid").fetch_all(pool).await?.into_iter().map(|r| Career {
        id: r.get("id"), title: r.get("title"), theme: r.get("theme"), capstone: r.get("capstone"), keywords: tags(&r.get::<String, _>("keywords")),
        skills: serde_json::from_str(&r.get::<String, _>("skills")).unwrap_or_default(), content: serde_json::from_str(&r.get::<String, _>("content")).unwrap_or(Value::Null),
    }).collect())
}

/* ───────── YouTube lookup cache ───────── */
pub async fn cache_get(pool: &Db, key: &str) -> Result<Option<(Option<String>, String, String)>> {
    Ok(sqlx::query("SELECT youtube_id,title,channel FROM video_cache WHERE key=?").bind(key).fetch_optional(pool).await?
        .map(|r| (r.get::<Option<String>, _>("youtube_id"), r.get::<Option<String>, _>("title").unwrap_or_default(), r.get::<Option<String>, _>("channel").unwrap_or_default())))
}
pub async fn cache_put(pool: &Db, key: &str, id: Option<&str>, title: &str, channel: &str) -> Result<()> {
    sqlx::query("INSERT INTO video_cache(key,youtube_id,title,channel,created_at) VALUES(?,?,?,?,?) ON CONFLICT(key) DO UPDATE SET youtube_id=excluded.youtube_id,title=excluded.title,channel=excluded.channel,created_at=excluded.created_at")
        .bind(key).bind(id).bind(title).bind(channel).bind(now_ms()).execute(pool).await?;
    Ok(())
}
pub async fn cache_age_ms(pool: &Db, key: &str) -> Result<Option<i64>> {
    Ok(sqlx::query("SELECT created_at FROM video_cache WHERE key=?").bind(key).fetch_optional(pool).await?.map(|r| now_ms() - r.get::<i64, _>("created_at")))
}

/* ───────── dates ───────── */
/// "YYYY-MM-DD" (UTC) for a unix-millisecond timestamp.
pub fn iso_date(ms: i64) -> String {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}
/// Oldest publish date still considered fresh (`years` before now).
pub fn cutoff_date(now: i64, years: i64) -> String { iso_date(now - years * 365 * 86_400_000 - years / 4 * 86_400_000) }

/* ───────── AI-discovered content ───────── */
#[derive(Clone, Debug, Serialize)]
pub struct RunRow { pub goal_key: String, pub title: String, pub status: String, pub model: Option<String>, pub error: Option<String>, pub counts: Value, pub started_at: i64, pub finished_at: Option<i64> }

pub async fn goal_content(pool: &Db, key: &str, kind: &str) -> Result<Vec<(Value, Option<String>)>> {
    Ok(sqlx::query("SELECT data,published FROM goal_content WHERE goal_key=? AND kind=? ORDER BY id").bind(key).bind(kind).fetch_all(pool).await?.into_iter()
        .filter_map(|r| serde_json::from_str::<Value>(&r.get::<String, _>("data")).ok().map(|v| (v, r.get::<Option<String>, _>("published")))).collect())
}
/// Replace the AI-sourced rows of one kind for a goal (atomic). Empty `items` leaves the old rows alone.
pub async fn replace_goal_content(pool: &Db, key: &str, kind: &str, items: &[(String, Value, Option<String>)], now: i64) -> Result<()> {
    if items.is_empty() { return Ok(()); }
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM goal_content WHERE goal_key=? AND kind=? AND source='ai'").bind(key).bind(kind).execute(&mut *tx).await?;
    for (uniq, data, published) in items {
        sqlx::query("INSERT OR IGNORE INTO goal_content(goal_key,kind,uniq,data,published,source,created_at) VALUES(?,?,?,?,?,'ai',?)")
            .bind(key).bind(kind).bind(uniq).bind(data.to_string()).bind(published).bind(now).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}
pub async fn run_get(pool: &Db, key: &str) -> Result<Option<RunRow>> { Ok(runs_where(pool, Some(key)).await?.into_iter().next()) }
pub async fn runs(pool: &Db) -> Result<Vec<RunRow>> { runs_where(pool, None).await }
async fn runs_where(pool: &Db, key: Option<&str>) -> Result<Vec<RunRow>> {
    let rows = match key {
        Some(k) => sqlx::query("SELECT * FROM content_runs WHERE goal_key=?").bind(k).fetch_all(pool).await?,
        None => sqlx::query("SELECT * FROM content_runs ORDER BY started_at DESC").fetch_all(pool).await?,
    };
    Ok(rows.into_iter().map(|r| RunRow { goal_key: r.get("goal_key"), title: r.get("title"), status: r.get("status"), model: r.get("model"), error: r.get("error"),
        counts: serde_json::from_str(&r.get::<String, _>("counts")).unwrap_or(Value::Null), started_at: r.get("started_at"), finished_at: r.get("finished_at") }).collect())
}
pub async fn run_start(pool: &Db, key: &str, title: &str, model: &str, now: i64) -> Result<()> {
    sqlx::query("INSERT INTO content_runs(goal_key,title,status,model,error,counts,started_at,finished_at) VALUES(?,?, 'running', ?, NULL, '{}', ?, NULL)
        ON CONFLICT(goal_key) DO UPDATE SET title=excluded.title,status='running',model=excluded.model,error=NULL,started_at=excluded.started_at,finished_at=NULL")
        .bind(key).bind(title).bind(model).bind(now).execute(pool).await?;
    Ok(())
}
pub async fn run_finish(pool: &Db, key: &str, error: Option<&str>, counts: &Value, now: i64) -> Result<()> {
    sqlx::query("UPDATE content_runs SET status=?, error=?, counts=?, finished_at=? WHERE goal_key=?")
        .bind(if error.is_some() { "failed" } else { "done" }).bind(error).bind(counts.to_string()).bind(now).bind(key).execute(pool).await?;
    Ok(())
}
/// A run left "running" by a crashed process must not block refreshes forever.
pub async fn runs_clear_stale(pool: &Db) -> Result<()> {
    sqlx::query("UPDATE content_runs SET status='failed', error='interrupted by a restart', finished_at=? WHERE status='running'").bind(now_ms()).execute(pool).await?;
    Ok(())
}
pub async fn content_totals(pool: &Db) -> Result<Value> {
    let mut o = serde_json::Map::new();
    for k in ["video", "article", "movie", "playlist", "influencer"] {
        let n: i64 = sqlx::query("SELECT COUNT(*) AS n FROM goal_content WHERE kind=?").bind(k).fetch_one(pool).await?.get("n");
        o.insert(format!("{k}s"), json!(n));
    }
    Ok(Value::Object(o))
}

pub async fn date_get(pool: &Db, id: &str) -> Result<Option<(Option<String>, i64)>> {
    Ok(sqlx::query("SELECT published,checked_at FROM video_dates WHERE youtube_id=?").bind(id).fetch_optional(pool).await?.map(|r| (r.get::<Option<String>, _>("published"), r.get::<i64, _>("checked_at"))))
}
pub async fn date_put(pool: &Db, id: &str, published: Option<&str>) -> Result<()> {
    sqlx::query("INSERT INTO video_dates(youtube_id,published,checked_at) VALUES(?,?,?) ON CONFLICT(youtube_id) DO UPDATE SET published=excluded.published,checked_at=excluded.checked_at")
        .bind(id).bind(published).bind(now_ms()).execute(pool).await?;
    Ok(())
}
/// A failed lookup is remembered just long enough to avoid hammering YouTube while it is unreachable (retry in ~10 minutes).
pub async fn date_put_retry_soon(pool: &Db, id: &str) -> Result<()> {
    sqlx::query("INSERT INTO video_dates(youtube_id,published,checked_at) VALUES(?,NULL,?) ON CONFLICT(youtube_id) DO UPDATE SET checked_at=excluded.checked_at WHERE video_dates.published IS NULL")
        .bind(id).bind(now_ms() - 86_400_000 + 600_000).execute(pool).await?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct InfluencerRow { pub name: String, pub platform: String, pub url: String, pub why: String, pub tags: Vec<String> }
pub async fn influencers(pool: &Db) -> Result<Vec<InfluencerRow>> {
    Ok(sqlx::query("SELECT name,platform,url,why,tags FROM influencers ORDER BY id").fetch_all(pool).await?.into_iter()
        .map(|r| InfluencerRow { name: r.get("name"), platform: r.get("platform"), url: r.get("url"), why: r.get("why"), tags: tags(&r.get::<String, _>("tags")) }).collect())
}

/* ───────── playlist health ───────── */
pub async fn playlist_status_get(pool: &Db, id: &str) -> Result<Option<(bool, i64)>> {
    Ok(sqlx::query("SELECT ok,checked_at FROM playlist_status WHERE playlist_id=?").bind(id).fetch_optional(pool).await?.map(|r| (r.get::<i64, _>("ok") != 0, r.get::<i64, _>("checked_at"))))
}
pub async fn playlist_status_put(pool: &Db, id: &str, ok: bool) -> Result<()> {
    sqlx::query("INSERT INTO playlist_status(playlist_id,ok,checked_at) VALUES(?,?,?) ON CONFLICT(playlist_id) DO UPDATE SET ok=excluded.ok,checked_at=excluded.checked_at")
        .bind(id).bind(ok as i64).bind(now_ms()).execute(pool).await?;
    Ok(())
}
