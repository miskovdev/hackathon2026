//! Agent layer.
//!
//! * With `AI_API_KEY` set, every task calls the configured LLM (OpenAI-compatible or Anthropic).
//! * The model call is wrapped in: timeout → one retry → deterministic rule-based fallback. The response always says
//!   which one answered (`source: "model" | "fallback"`) and why the model was skipped (`error`).
//! * The LLM never invents plan numbers: hours/weeks/diffs come from the engine and are passed to the model as facts.
//! * LLM output is validated (known goal ids, known skill ids, level ranges); anything else counts as a failed call.
//! * `simulate_outage` makes the model call fail on purpose so the fallback can be shown on camera.
use crate::{config::AiConfig, db::Career, engine, model::*};
use regex::Regex;
use serde::Serialize;
use serde_json::{json, Value};
use std::{future::Future, time::Duration};

#[derive(Debug, Clone, Serialize)]
pub struct AgentResult<T: Serialize> {
    pub data: T,
    pub source: &'static str,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Agent {
    pub cfg: AiConfig,
    http: reqwest::Client,
}

pub struct Ctx<'a> {
    pub cat: &'a Catalog,
    pub user: &'a User,
    pub careers: &'a [Career],
    pub themes: &'a [String],
    pub now: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Extra { pub id: i64, pub level: i64, pub why: String }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Interpretation {
    pub goal_id: Option<String>,
    pub direction: String,
    pub confidence: f64,
    pub reasons: Vec<String>,
    pub alternatives: Vec<String>,
    pub extras: Vec<Extra>,
    pub custom: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Action {
    pub label: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub value: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatReply {
    pub text: String,
    pub actions: Vec<Action>,
    pub payload: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Explanation { pub text: String }

fn list(a: &[String]) -> String {
    match a.len() {
        0 | 1 => a.join(""),
        _ => format!("{} and {}", a[..a.len() - 1].join(", "), a[a.len() - 1]),
    }
}
fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
fn act(label: impl Into<String>, kind: &str, value: Value) -> Action { Action { label: label.into(), kind: kind.into(), value } }

/* ───────── model plumbing ───────── */
impl Agent {
    pub fn new(cfg: AiConfig) -> Self {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(cfg.timeout_secs)).build().expect("http client");
        Agent { cfg, http }
    }

    /// One LLM round-trip. Errors are plain strings that never contain the key.
    /// For HTTP errors the provider's own `error.message` is included (key redacted, truncated) so a 400 is diagnosable.
    pub async fn complete(&self, system: &str, user: &str, json_out: bool) -> Result<String, String> {
        self.complete_t(system, user, json_out, None).await
    }

    /// Same as `complete` with a per-call timeout (long generations such as content curation need more than the default).
    pub async fn complete_t(&self, system: &str, user: &str, json_out: bool, timeout: Option<Duration>) -> Result<String, String> {
        let key = self.cfg.api_key.as_deref().ok_or("AI is not configured (set AI_API_KEY in .env)")?;
        let anthropic = self.cfg.provider == "anthropic";
        // Newer OpenAI models (gpt-5 family, o-series) reject `temperature` and `max_tokens`, so the OpenAI-style
        // request sticks to model + messages (+ response_format, dropped automatically if the server refuses it).
        let mut use_json_mode = !anthropic && json_out && self.cfg.json_mode;
        for attempt in 0..2 {
            let req = if anthropic {
                let url = format!("{}/v1/messages", self.cfg.base_url);
                let body = json!({"model": self.cfg.model, "max_tokens": 1800, "system": system, "messages": [{"role": "user", "content": user}]});
                self.http.post(url).header("x-api-key", key).header("anthropic-version", "2023-06-01").json(&body)
            } else {
                let url = format!("{}/chat/completions", self.cfg.base_url);
                let mut body = json!({"model": self.cfg.model, "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]});
                if use_json_mode { body["response_format"] = json!({"type": "json_object"}); }
                self.http.post(url).bearer_auth(key).json(&body)
            };
            let req = match timeout { Some(t) => req.timeout(t), None => req };
            let res = req.send().await.map_err(|e| if e.is_timeout() { "model timed out".to_string() } else if e.is_connect() { "model unreachable".to_string() } else { "model request failed".to_string() })?;
            let status = res.status();
            if !status.is_success() {
                let raw = res.text().await.unwrap_or_default();
                let detail = provider_error(&raw, key);
                // 400 with JSON mode on: some servers/models don't support response_format. Retry once without it.
                if status.as_u16() == 400 && use_json_mode && attempt == 0 {
                    tracing::warn!("model rejected response_format ({detail}); retrying without JSON mode");
                    use_json_mode = false;
                    continue;
                }
                return Err(match detail.as_str() { "" => format!("model returned HTTP {}", status.as_u16()), d => format!("model returned HTTP {}: {d}", status.as_u16()) });
            }
            let v: Value = res.json().await.map_err(|_| "model returned invalid JSON".to_string())?;
            let text = if anthropic { v["content"][0]["text"].as_str() } else { v["choices"][0]["message"]["content"].as_str() };
            return text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).ok_or_else(|| "model returned an empty answer".to_string());
        }
        Err("model request failed".into())
    }

    /// timeout → retry once → rule-based fallback. Never fails.
    pub async fn run<T, F, Fut>(&self, outage: bool, rules: impl FnOnce() -> T, model: F) -> AgentResult<T>
    where T: Serialize, F: Fn() -> Fut, Fut: Future<Output = Result<T, String>> {
        let mut last = String::new();
        if outage || self.cfg.configured() {
            for attempt in 0..2 {
                let r = if outage { tokio::time::sleep(Duration::from_millis(500)).await; Err("Model unreachable (simulated outage)".to_string()) } else { model().await };
                match r {
                    Ok(data) => return AgentResult { data, source: "model", error: None },
                    Err(e) => { tracing::warn!("agent attempt {} failed: {e}", attempt + 1); last = e; if attempt == 0 { tokio::time::sleep(Duration::from_millis(250)).await; } }
                }
            }
        } else {
            last = "AI is not configured (set AI_API_KEY in .env)".into();
        }
        AgentResult { data: rules(), source: "fallback", error: Some(last) }
    }
}

/// Pull `error.message` out of a provider error body; never echo the whole body, never the key.
fn provider_error(raw: &str, key: &str) -> String {
    let v: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    let msg = v["error"]["message"].as_str().or_else(|| v["error"].as_str()).or_else(|| v["message"].as_str()).unwrap_or("");
    let mut msg = if key.len() >= 4 { msg.replace(key, "[redacted]") } else { msg.to_string() };
    msg = msg.split_whitespace().collect::<Vec<_>>().join(" ");
    if msg.chars().count() > 200 { msg = msg.chars().take(200).collect::<String>() + "…"; }
    msg
}

pub(crate) fn extract_json(text: &str) -> Option<Value> {
    let (a, b) = (text.find('{')?, text.rfind('}')?);
    if b <= a { return None; }
    serde_json::from_str(&text[a..=b]).ok()
}

fn profile_json(c: &Ctx) -> Value {
    let mut skills: Vec<(i64, i64)> = c.user.skills.iter().map(|(&id, s)| (id, s.level)).collect();
    skills.sort_by(|a, b| b.1.cmp(&a.1));
    json!({
        "currentRole": c.user.role_id.as_deref().and_then(|r| c.cat.goal(r)).map(|g| g.title.clone()),
        "yearsExperience": c.user.years,
        "skills": skills.iter().take(40).map(|(id, l)| json!({"name": c.cat.name(*id), "level": l})).collect::<Vec<_>>(),
    })
}

/* ───────── shared helpers (also used by the rules) ───────── */
pub fn score_goals<'a>(cat: &'a Catalog, text: &str) -> Vec<(&'a GoalTpl, f64, Vec<String>)> {
    // "using my frontend background" names where the person comes from, not where they want to go
    let source = Regex::new(r"\b(?:using|with|from|leveraging|given|based on|coming from)\s+(?:my|our|the)\s+[a-z+# ]{2,30}?\s+(?:background|experience|skills)\b").unwrap();
    let text = source.replace_all(&text.to_lowercase(), " ").to_string();
    let cleaned: String = text.chars().map(|ch| if ch.is_ascii_lowercase() || ch.is_ascii_digit() || "+#. ".contains(ch) { ch } else { ' ' }).collect();
    let t = format!(" {cleaned} ");
    let senior = Regex::new(r"\b(senior|lead|manage|principal|staff)\b").unwrap();
    let mut out: Vec<(&GoalTpl, f64, Vec<String>)> = cat.goals.iter().filter_map(|g| {
        let (mut s, mut hits) = (0.0, vec![]);
        for k in &g.keywords {
            let k = k.to_lowercase();
            let hit = if k.chars().count() <= 2 { t.contains(&format!(" {k} ")) } else { Regex::new(&format!(r"\b{}", regex::escape(&k))).map_or(false, |re| re.is_match(&t)) };
            if hit { s += if k.contains(' ') { 3.0 } else { 2.0 }; hits.push(k); }
        }
        if t.contains(&g.title.to_lowercase()) { s += 4.0; }
        for &id in g.skills.keys() {
            let n = cat.name(id).to_lowercase();
            if n.chars().count() > 3 && t.contains(&n) { s += 1.5; hits.push(cat.name(id)); }
        }
        if senior.is_match(&t) && g.rank >= 3 { s += 0.5; }
        let mut seen = vec![]; hits.retain(|h| if seen.contains(h) { false } else { seen.push(h.clone()); true });
        (s > 0.0).then_some((g, s, hits))
    }).collect();
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn occupation(text: &str) -> String {
    let re = Regex::new(r"(?i)\b(?:become|be|work as|working as|career as|career in|train as|retrain as|switch to|move into|go into|get into|pursue|pursuing)\s+(?:an?|the)?\s*([a-z][a-z' \-]{2,40}?)(?:\s+(?:who|that|and|with|using|in|at|for|so)\b|[.,!?]|$)").unwrap();
    let raw = re.captures(text).map(|c| c[1].to_string()).unwrap_or_else(|| text.to_string());
    raw.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect()
}

fn match_blueprint<'a>(text: &str, careers: &'a [Career]) -> Option<(&'a Career, usize)> {
    let t = text.to_lowercase();
    careers.iter().map(|b| (b, b.keywords.iter().filter(|k| Regex::new(&format!(r"\b{}", regex::escape(k))).map_or(false, |re| re.is_match(&t))).count() * 2))
        .filter(|x| x.1 > 0).max_by_key(|x| x.1)
}

fn search_article(title: &str, q: &str, why: &str) -> Value {
    json!({"title": title, "source": "google.com", "url": format!("https://www.google.com/search?q={}", urlencode(q)), "why": why})
}
pub fn urlencode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn blueprint_plan(bp: &Career, skills: Option<Vec<Value>>, theme: Option<String>) -> Value {
    let c = &bp.content;
    let videos: Vec<Value> = c["videos"].as_array().unwrap_or(&vec![]).iter().map(|v| json!({
        "youtubeId": v["youtube_id"], "title": v["title"], "channel": v["channel"], "kind": v["kind"]
    })).collect();
    json!({
        "title": bp.title, "generic": false, "origin": "curated", "capstone": bp.capstone, "theme": theme.unwrap_or_else(|| bp.theme.clone()),
        "skills": skills.unwrap_or_else(|| bp.skills.clone()),
        "content": {"movies": c["movies"], "videos": videos, "articles": c["articles"]},
    })
}

fn generic_plan(text: &str) -> Value {
    let x = occupation(text);
    let title = cap(&x);
    let g = [("core concepts", 3, "The vocabulary and ideas everything else builds on."), ("essential techniques", 4, "The hands-on core of the work."),
        ("tools & equipment", 3, "Using the standard tools confidently."), ("standards & safety", 3, "What professionals are expected to get right."),
        ("real-world practice", 4, "Doing it for real, with feedback."), ("mentors & community", 2, "Finding people who are already doing it.")];
    json!({
        "title": title, "generic": true, "origin": "generic", "theme": "focus",
        "capstone": format!("Complete one small real-world project as a {x} and ask an experienced person for feedback."),
        "skills": g.iter().map(|(n, l, w)| json!({"name": format!("{title}: {n}"), "level": l, "why": w})).collect::<Vec<_>>(),
        "content": {"movies": [], "articles": [
            search_article(&format!("How to become a {x}"), &format!("how to become a {x}"), "Search results to find training routes and requirements."),
            json!({"title": "Occupational Outlook Handbook", "source": "bls.gov", "url": "https://www.bls.gov/ooh/", "why": "Duties, pay and outlook for many careers (US data)."})],
            "videos": [{"title": format!("{x} for beginners"), "channel": "", "kind": "Tutorial", "query": format!("{x} for beginners")},
                {"title": format!("A day in the life of a {x}"), "channel": "", "kind": "Documentary", "query": format!("a day in the life of a {x}")},
                {"title": format!("How to become a {x}"), "channel": "", "kind": "Explainer", "query": format!("how to become a {x}")}]},
    })
}

fn interp_custom(plan: Value, confidence: f64, reasons: Vec<String>) -> Interpretation {
    Interpretation { goal_id: None, direction: "custom".into(), confidence, reasons, alternatives: vec![], extras: vec![], custom: Some(plan) }
}

/* ───────── rule-based fallback (deterministic, always available) ───────── */
pub fn rules_interpret(c: &Ctx, text: &str, from_model_failure: bool) -> Interpretation {
    let mut ranked = score_goals(c.cat, text);
    // moving "to" the role you already have is meaningless — demote it unless nothing else matches
    if ranked.iter().any(|r| Some(r.0.id.as_str()) != c.user.role_id.as_deref()) { ranked.retain(|r| Some(r.0.id.as_str()) != c.user.role_id.as_deref()); }
    let bp = match_blueprint(text, c.careers);
    let beats = |s: f64| bp.map_or(false, |(_, bs)| bs as f64 >= s);
    if ranked.is_empty() || ranked[0].1 < 2.0 || beats(ranked[0].1) {
        if let Some((b, _)) = bp {
            let n = b.skills.len();
            return interp_custom(blueprint_plan(b, None, None), if from_model_failure { 0.6 } else { 0.8 }, vec![
                format!("**{}** is outside tech, so this is a full career change rather than a stack switch.", b.title),
                format!("I drafted {n} skills in the order a beginner usually needs them — edit, add or remove any in the next step."),
                "What carries over from your current career: structured learning, deliberate practice and tracking progress.".into()]);
        }
        let p = generic_plan(text);
        let title = p["title"].as_str().unwrap_or("").to_string();
        return interp_custom(p, if from_model_failure { 0.3 } else { 0.5 }, vec![
            format!("I don’t have a curated plan for **{title}**, so I drafted a generic starter plan."),
            if from_model_failure { "The AI model couldn’t be reached, so this is a generic starter — try again later for a tailored skill list, videos and music.".into() }
            else { "Connect an AI key (AI_API_KEY in .env) and I’ll draft a skill list, career stages, videos and music specific to this profession.".into() },
            "You can rename or replace the skills in the next step.".into()]);
    }
    let (goal, score, hits) = (&ranked[0].0, ranked[0].1, &ranked[0].2);
    let second = ranked.get(1).map_or(1.0, |r| r.1);
    let conf = (0.45 + score / (score + second) * 0.45 + (score / 40.0).min(0.1)).min(0.96);
    let strengths: Vec<String> = c.user.skills.iter().filter(|(id, s)| s.level >= 3 && goal.skills.contains_key(id)).map(|(&id, _)| c.cat.name(id)).collect();
    let mut gaps_n: Vec<(i64, i64)> = goal.skills.iter().filter(|(&id, &n)| engine::level(c.user, id) < n).map(|(&id, &n)| (id, n)).collect();
    gaps_n.sort_by_key(|(id, n)| -(n - engine::level(c.user, *id)));
    let mut reasons = vec![format!("Your wording points to **{}**{}.", goal.title,
        if hits.is_empty() { String::new() } else { format!(" (signals: {})", hits.iter().take(4).cloned().collect::<Vec<_>>().join(", ")) })];
    reasons.push(if strengths.is_empty() { "You’d be starting mostly from scratch, so the path begins with fundamentals.".into() }
        else { format!("You already carry over {} — that is a real head start.", list(&strengths.iter().take(4).cloned().collect::<Vec<_>>())) });
    if let Some((id, _)) = gaps_n.first() { reasons.push(format!("{} skills need work; the biggest jump is {}.", gaps_n.len(), c.cat.name(*id))); }
    let t = text.to_lowercase();
    let mut extras = vec![];
    let mut add = |re: &str, id: i64, why: &str| {
        if Regex::new(re).unwrap().is_match(&t) && !goal.skills.contains_key(&id) && c.cat.skills.contains_key(&id) { extras.push(Extra { id, level: 3, why: why.into() }); }
    };
    add(r"(product|ship|startup|build)", 559, "You mention building products — prompt craft pays off quickly.");
    add(r"(reliab|production|uptime|incident|scal)", 134, "You mention reliability — observability is the first lever.");
    add(r"(lead|team|mentor)", 231, "You mention leading people — agile practice is the common language.");
    Interpretation {
        goal_id: Some(goal.id.clone()), direction: engine::direction_for(c.user, c.cat, goal).into(),
        confidence: if from_model_failure { 0.5 } else { conf }, alternatives: ranked.iter().skip(1).take(2).map(|r| r.0.id.clone()).collect(),
        reasons: if from_model_failure { vec![format!("Keyword match: {}.", hits.join(", "))] } else { reasons }, extras, custom: None,
    }
}

pub fn rules_explain(c: &Ctx, skill_id: i64) -> String {
    let Some(g) = &c.user.goal else { return "Set a goal first.".into() };
    let Some(&need) = g.targets.get(&skill_id) else { return format!("{} is not part of your current goal.", c.cat.name(skill_id)) };
    let have = engine::level(c.user, skill_id);
    let lv = |n: i64| ["None", "Aware", "Beginner", "Working", "Advanced", "Expert"][n.clamp(0, 5) as usize];
    let chain: Vec<String> = c.cat.chain(skill_id).iter().map(|s| s.name.clone()).collect();
    let kids: Vec<String> = c.cat.children(skill_id).iter().filter(|k| g.targets.contains_key(&k.id)).map(|k| k.name.clone()).collect();
    let plan = engine::plan(c.cat, c.user, c.now);
    let first = plan.todo().find(|s| s.skill_id == Some(skill_id));
    let mut t = format!("**{}** is in your path because {} expects **{}** (L{need}); you’re at {} (L{have}). ", c.cat.name(skill_id), g.title, lv(need), lv(have));
    if chain.len() > 1 { t += &format!("It sits under {}, so that foundation carries over. ", chain[..chain.len() - 1].join(" › ")); }
    if !kids.is_empty() { t += &format!("It also unlocks {} later in your path. ", list(&kids)); }
    t += &match first { Some(s) => format!("Start with “{}” (~{} h).", s.label, s.hours), None => "You already meet this one.".into() };
    t
}

/// "I want to become / be / work as / switch to <any profession>" — technical or not.
pub fn wants_career(t: &str) -> bool {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| Regex::new(concat!(
        r"\b(become|becoming|who do i want|want to be\b|wish to be\b|like to be\b|hope to be\b|dream of being|dream job)",
        r"|\b(work|working|train|training|retrain|retraining|qualify|qualifying|study|studying) (as|to be|to become)\b",
        r"|\bcareer (as|in|change|switch|move|path in)\b|\bchange (careers?|professions?|jobs?)\b|\b(new|different) (career|profession|job|trade)\b",
        r"|\b(switch|switching|move|moving|transition|transitioning|pivot|pivoting|go|going|get|getting|break|breaking) (to|into) (a|an|the)? ?(career|profession|trade|job|role|field|industry)\b",
        r"|\b(switch|switching|move|moving|transition|transitioning|pivot|pivoting) (to|into) (a |an |the )?[a-z]",
        r"|\bi(?:'m| am) (?:a|an) .{2,30} (?:and|but) (?:want|wish|would like)\b",
    )).unwrap()).is_match(t)
}

#[derive(PartialEq)]
pub enum Intent { Become, Matched, Generic }

/// Deterministic chat: grounded in the engine, returns real previews and actions.
pub fn rules_chat(c: &Ctx, text: &str) -> (ChatReply, Intent) {
    let t = text.to_lowercase();
    let reply = |text: String, actions: Vec<Action>, i: Intent| (ChatReply { text, actions, payload: None }, i);
    if wants_career(&t) { return reply(String::new(), vec![], Intent::Become); }
    let Some(goal) = &c.user.goal else {
        return reply("You don’t have a goal yet. Tell me who you want to become and I’ll map it to skills.".into(), vec![act("Pick a goal", "goto", json!("goal"))], Intent::Matched);
    };
    let plan = engine::plan(c.cat, c.user, c.now);
    if Regex::new(r"(next|what should i|continue|start)").unwrap().is_match(&t) {
        let Some(n) = plan.next() else { return reply("You’ve finished every step — time for the capstone demo and picking your next goal. 🎉".into(), vec![], Intent::Matched) };
        let why = match n.phase { 1 => "fundamentals unlock everything after them.", 2 => "you’ve earned the right to apply it on real work.", _ => "the basics are done and this is what makes you production-ready." };
        let mut actions = vec![act("Open path", "goto", json!("path")), act("Mark as done", "done", json!(n.id))];
        if let Some(sid) = n.skill_id { actions.push(act("Find resources", "discover", json!(sid))); }
        return reply(format!("Do **{} — {}** next (~{} h). {} It comes first because {why}", n.skill_name, n.label, n.hours, n.desc), actions, Intent::Matched);
    }
    if Regex::new(r"(progress|how am i|status|doing)").unwrap().is_match(&t) {
        return reply(format!("You’re **{}%** through the path to {}: {} steps done, {} to go (~{} h, about {} weeks at {} h/week).", plan.pct, goal.title, plan.done_count, plan.todo_count, plan.remaining, plan.weeks, plan.pace),
            vec![act("See progress", "goto", json!("progress"))], Intent::Matched);
    }
    let hrs = Regex::new(r"(\d{1,2})\s*(h|hr|hrs|hours)").unwrap().captures(&t).and_then(|m| m[1].parse::<i64>().ok());
    if hrs.is_some() || Regex::new(r"(faster|speed|quicker|slower|pace)").unwrap().is_match(&t) {
        let h = hrs.map_or(plan.pace + 4, |h| h.clamp(1, 30));
        let d = engine::preview(c.cat, c.user, c.now, |u| engine::apply_pace(u, h)).unwrap();
        return reply(format!("At **{h} h/week** you’d finish in {} weeks instead of {} ({}{} wk). Want me to apply it?", plan.weeks + d.weeks_delta, plan.weeks, if d.weeks_delta <= 0 { "" } else { "+" }, d.weeks_delta),
            vec![act(format!("Set {h} h/week"), "pace", json!(h))], Intent::Matched);
    }
    let skill = c.cat.find_skill_by_text(&t);
    if let Some(s) = skill {
        let in_goal = goal.targets.contains_key(&s.id);
        if in_goal && Regex::new(r"(remove|drop|skip|don.?t need)").unwrap().is_match(&t) {
            let d = engine::preview(c.cat, c.user, c.now, |u| engine::apply_remove(u, s.id)).unwrap();
            return reply(format!("Dropping **{}** removes {} steps ({} h). Heads-up: {} normally expects it, so you may need it for interviews or on the job.", s.name, d.removed.len(), d.hours_delta.abs(), goal.title),
                vec![act(format!("Remove {}", s.name), "remove", json!(s.id))], Intent::Matched);
        }
        if !in_goal && Regex::new(r"(add|include|learn|want)").unwrap().is_match(&t) {
            let d = engine::preview(c.cat, c.user, c.now, |u| engine::apply_add(u, s.id, 3)).unwrap();
            return reply(format!("Adding **{}** at Working level adds {} steps (+{} h, +{} wk).", s.name, d.added.len(), d.hours_delta, d.weeks_delta),
                vec![act(format!("Add {}", s.name), "add", json!(s.id))], Intent::Matched);
        }
        if in_goal && Regex::new(r"(why|explain|what.*for)").unwrap().is_match(&t) { return reply(rules_explain(c, s.id), vec![], Intent::Matched); }
    }
    reply("I can tell you what to do next, check progress, explain why a skill is in your path, or re-plan (try “I only have 4 hours a week” or “drop Jenkins”).".into(), vec![], Intent::Generic)
}

fn interp_to_chat(c: &Ctx, i: &Interpretation) -> ChatReply {
    if let Some(p) = &i.custom {
        let names: Vec<String> = p["skills"].as_array().unwrap_or(&vec![]).iter().take(5).filter_map(|s| s["name"].as_str().map(String::from)).collect();
        return ChatReply { text: format!("{} Starting skills: {}…", i.reasons.join(" "), list(&names)),
            actions: vec![act(format!("Use “{}”", p["title"].as_str().unwrap_or("this goal")), "useCustom", json!("x"))], payload: Some(p.clone()) };
    }
    if let Some(g) = i.goal_id.as_deref().and_then(|g| c.cat.goal(g)) {
        return ChatReply { text: i.reasons.join(" "), actions: vec![act(format!("Use {}", g.title), "useGoal", json!(g.id))], payload: None };
    }
    ChatReply { text: i.reasons.first().cloned().unwrap_or_default(), actions: vec![], payload: None }
}

/// Models often copy the example's wrapper keys ({"customCareer": {...}}) or answer with a different shape; accept those.
pub(crate) fn normalize_interpretation(mut v: Value) -> Result<Value, String> {
    for _ in 0..2 {
        // unwrap {"templateMatch": {...}} / {"customCareer": {...}} / {"answer": {...}} / {"result": {...}}
        let inner = ["templateMatch", "customCareer", "answer", "result", "response", "data"].iter().find_map(|k| v.get(*k).filter(|x| x.is_object()).cloned());
        match inner {
            Some(mut i) => {
                if i.get("mode").is_none() && v.get("mode").is_some() { i["mode"] = v["mode"].clone(); }
                else if i.get("mode").is_none() { if v.get("templateMatch").is_some() { i["mode"] = json!("template"); } else if v.get("customCareer").is_some() { i["mode"] = json!("custom"); } }
                v = i;
            }
            None => break,
        }
    }
    if !v.is_object() { return Err("model answer was not an object".into()); }
    Ok(v)
}

/// 1–4 short reasons from `reasons` (array or string), or the common alternative keys; a neutral sentence when the model gave none.
pub(crate) fn reasons_of(v: &Value) -> Vec<String> {
    let clip = |r: &str| -> String { r.trim().chars().take(400).collect() };
    let mut out: Vec<String> = match &v["reasons"] {
        Value::Array(a) => a.iter().filter_map(|r| r.as_str()).map(clip).collect(),
        Value::String(t) => vec![clip(t)],
        _ => vec![],
    };
    if out.is_empty() {
        for k in ["reason", "rationale", "explanation", "summary", "why"] {
            if let Some(t) = v[k].as_str() { out.push(clip(t)); break; }
        }
    }
    out.retain(|r| !r.is_empty());
    out.truncate(4);
    if out.is_empty() {
        let t = v["title"].as_str().or_else(|| v["goalId"].as_str()).unwrap_or("this goal");
        out.push(format!("The agent matched your wish to **{t}**."));
    }
    out
}

/* ───────── LLM-backed tasks ───────── */
impl Agent {
    pub async fn interpret_goal(&self, c: &Ctx<'_>, text: &str, outage: bool) -> AgentResult<Interpretation> {
        self.run(outage, || rules_interpret(c, text, true), || async { self.llm_interpret(c, text).await }).await
    }

    async fn llm_interpret(&self, c: &Ctx<'_>, text: &str) -> Result<Interpretation, String> {
        let system = "You are the planning agent of Waypoint, a career-path app. Reply with ONE JSON object and nothing else. Be concrete and personal; no filler. \
EVERY lawful profession is in scope — technical or not (cook, nurse, electrician, teacher, pilot, farmer, barber...). Never refuse, never say a career is 'not technical' or out of scope: if no template fits, answer with customCareer and build the skills, stages, capstone, videos and films for that profession.";
        let ctx = json!({
            "wish": text, "profile": profile_json(c),
            "templates": c.cat.goals.iter().map(|g| json!({"id": g.id, "title": g.title, "kind": g.kind, "track": g.track, "blurb": g.blurb})).collect::<Vec<_>>(),
            "skillGraph": c.cat.skills.values().filter(|s| !s.custom).map(|s| json!({"id": s.id, "name": s.name})).collect::<Vec<_>>(),
            "themes": c.themes,
            "answerFormat": {
                "templateMatch": {"mode": "template", "goalId": "<id from templates>", "confidence": "0..1", "reasons": ["2-3 short personalised sentences; **bold** allowed"], "alternatives": ["<template id>", "<=2"], "extras": [{"skillId": "<id from skillGraph>", "level": "1-5", "why": "short"}]},
                "customCareer": {"mode": "custom", "title": "e.g. Professional Cook", "confidence": "0..1", "reasons": ["2-3 short sentences"], "capstone": "one concrete deliverable", "theme": "one of themes", "skills": [{"name": "", "level": "1-5", "why": "short"}], "stages": [{"title": "e.g. Commis chef", "note": "what you can do at this stage"}], "videos": [{"title": "", "channel": "", "kind": "Tutorial|Explainer|Course|Documentary", "query": "specific YouTube search query"}], "movies": [{"title": "", "year": 2007, "kind": "Film|Series|Documentary", "why": "short"}]},
                "rules": "Use templateMatch ONLY when a template is clearly the same profession or stack as the wish. For any other profession — especially outside tech, or when the closest template is merely related — use customCareer: 8-12 concrete skills ordered for a beginner (levels 1-5), 3-4 career stages from entry level to senior, one capstone, 3-4 videos (precise search queries, recent), 3-5 films/series."
            }
        });
        let out = self.complete(system, &ctx.to_string(), true).await?;
        let v = normalize_interpretation(extract_json(&out).ok_or("model did not return JSON")?)?;
        tracing::debug!("interpret answer keys: {:?}", v.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()));
        let reasons = reasons_of(&v);
        let confidence = v["confidence"].as_f64().unwrap_or(0.7).clamp(0.05, 0.98);
        let mode = v["mode"].as_str().unwrap_or(if v.get("goalId").is_some() { "template" } else if v.get("skills").is_some() { "custom" } else { "" });
        if mode == "template" {
            let id = v["goalId"].as_str().ok_or("missing goalId")?;
            let goal = c.cat.goal(id).ok_or("model chose an unknown goal")?;
            let alternatives = v["alternatives"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).filter(|x| *x != id && c.cat.goal(x).is_some()).take(2).map(String::from).collect()).unwrap_or_default();
            let extras = v["extras"].as_array().map(|a| a.iter().filter_map(|e| {
                let (sid, lv) = (e["skillId"].as_i64()?, e["level"].as_i64()?);
                (c.cat.skills.contains_key(&sid) && !goal.skills.contains_key(&sid) && (1..=5).contains(&lv)).then(|| Extra { id: sid, level: lv, why: e["why"].as_str().unwrap_or("").chars().take(200).collect() })
            }).take(3).collect()).unwrap_or_default();
            return Ok(Interpretation { goal_id: Some(goal.id.clone()), direction: engine::direction_for(c.user, c.cat, goal).into(), confidence, reasons, alternatives, extras, custom: None });
        }
        if mode == "custom" {
            let title: String = v["title"].as_str().ok_or("missing title")?.trim().chars().take(60).collect();
            let skills: Vec<Value> = v["skills"].as_array().ok_or("missing skills")?.iter().filter_map(|s| {
                let (n, l) = (s["name"].as_str()?.trim(), s["level"].as_i64()?);
                (!n.is_empty() && (1..=5).contains(&l)).then(|| json!({"name": n.chars().take(60).collect::<String>(), "level": l, "why": s["why"].as_str().unwrap_or("").chars().take(200).collect::<String>()}))
            }).take(12).collect();
            let stages: Vec<Value> = v["stages"].as_array().map(|a| a.iter().filter_map(|x| {
                let t = x["title"].as_str()?.trim();
                (!t.is_empty()).then(|| json!({"title": t.chars().take(60).collect::<String>(), "note": x["note"].as_str().unwrap_or("").chars().take(160).collect::<String>()}))
            }).take(5).collect()).unwrap_or_default();
            if title.is_empty() || skills.len() < 3 { return Err("model's custom plan was incomplete".into()); }
            let theme = v["theme"].as_str().filter(|t| c.themes.iter().any(|x| x == t)).unwrap_or("focus").to_string();
            let plan = if let Some((bp, _)) = match_blueprint(&format!("{title} {text}"), c.careers) {
                // curated, verified videos/films/articles beat model-invented ones
                let mut p = blueprint_plan(bp, Some(skills), Some(bp.theme.clone()));
                p["title"] = json!(title);
                p["stages"] = json!(stages);
                p
            } else {
                let videos: Vec<Value> = v["videos"].as_array().map(|a| a.iter().filter_map(|x| {
                    let t = x["title"].as_str()?;
                    Some(json!({"title": t, "channel": x["channel"].as_str().unwrap_or(""), "kind": x["kind"].as_str().unwrap_or("Tutorial"),
                        "query": x["query"].as_str().map(String::from).unwrap_or_else(|| format!("{t} {}", x["channel"].as_str().unwrap_or("")))}))
                }).take(4).collect()).unwrap_or_default();
                let movies: Vec<Value> = v["movies"].as_array().map(|a| a.iter().filter_map(|m| {
                    Some(json!({"title": m["title"].as_str()?, "year": m["year"].as_i64(), "kind": m["kind"].as_str().unwrap_or("Film"), "why": m["why"].as_str().unwrap_or("")}))
                }).take(5).collect()).unwrap_or_default();
                // model-written URLs are never trusted (hallucinated links) — articles are search links
                let articles = vec![search_article(&format!("How to become a {title}"), &format!("how to become a {title}"), "Search results to find training routes and requirements."),
                    search_article(&format!("{title}: beginner guides"), &format!("{title} beginner guide"), "Guides and courses to get started.")];
                json!({"title": title, "generic": false, "origin": "model", "capstone": v["capstone"].as_str().unwrap_or("Complete one small real-world project and ask an experienced person for feedback."),
                    "theme": theme, "skills": skills, "stages": stages, "content": {"movies": movies, "videos": videos, "articles": articles}})
            };
            return Ok(interp_custom(plan, confidence, reasons));
        }
        Err("model answer had an unknown mode".into())
    }

    pub async fn explain_skill(&self, c: &Ctx<'_>, skill_id: i64, outage: bool) -> AgentResult<Explanation> {
        let facts = rules_explain(c, skill_id);
        self.run(outage, || Explanation { text: facts.clone() }, || async {
            let g = c.user.goal.as_ref().ok_or("no goal")?;
            let ctx = json!({"skill": c.cat.name(skill_id), "goal": g.title, "targetLevel": g.targets.get(&skill_id), "currentLevel": engine::level(c.user, skill_id), "facts": facts});
            let t = self.complete("You are Waypoint's path coach. In 2-3 short sentences explain why this skill is in the user's path and what to do first. Use ONLY the facts provided; never invent numbers. **bold** is allowed, no lists.", &ctx.to_string(), false).await?;
            Ok(Explanation { text: t })
        }).await
    }

    pub async fn chat(&self, c: &Ctx<'_>, text: &str, outage: bool) -> AgentResult<ChatReply> {
        let (rule, intent) = rules_chat(c, text);
        if intent == Intent::Become {
            let r = self.interpret_goal(c, text, outage).await;
            let reply = interp_to_chat(c, &r.data);
            return AgentResult { data: reply, source: r.source, error: r.error };
        }
        self.run(outage, || rule.clone(), || async {
            let plan = engine::plan(c.cat, c.user, c.now);
            let ctx = json!({
                "question": text, "answerFromPlanner": if intent == Intent::Matched { Some(&rule.text) } else { None },
                "goal": c.user.goal.as_ref().map(|g| &g.title), "progressPct": plan.pct, "remainingHours": plan.remaining, "weeksLeft": plan.weeks, "paceHoursPerWeek": plan.pace,
                "nextStep": plan.next().map(|s| format!("{} — {} (~{} h)", s.skill_name, s.label, s.hours)), "profile": profile_json(c),
            });
            let sys = "You are Waypoint's path coach inside a learning-path app. Answer in at most 3 short, friendly sentences. When 'answerFromPlanner' is present, restate it naturally and keep every number exactly. Never invent hours, dates or steps. If the question is out of scope, say what you can help with: next step, progress, why a skill matters, re-planning. **bold** is allowed, no lists.";
            let t = self.complete(sys, &ctx.to_string(), false).await?;
            Ok(ChatReply { text: t, actions: rule.actions.clone(), payload: None })
        }).await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn provider_error_is_short_and_redacted() {
        let raw = r#"{"error":{"message":"Unsupported value: 'temperature' does not support 0.2 with this model. Key sk-secret-123 is bad"}}"#;
        let d = provider_error(raw, "sk-secret-123");
        assert!(d.starts_with("Unsupported value: 'temperature'"));
        assert!(!d.contains("sk-secret-123"));
        assert_eq!(provider_error("<html>oops</html>", "sk-secret-123"), "");
        let long = format!(r#"{{"error":{{"message":"{}"}}}}"#, "x".repeat(500));
        assert!(provider_error(&long, "k").chars().count() <= 201);
    }

    use super::*;

    #[test]
    fn tolerant_of_wrapped_or_reasonless_model_answers() {
        let wrapped = normalize_interpretation(json!({"customCareer": {"title": "Nurse", "skills": [], "reasons": "A career change."}})).unwrap();
        assert_eq!(wrapped["mode"], "custom"); assert_eq!(reasons_of(&wrapped), vec!["A career change."]);
        let t = normalize_interpretation(json!({"templateMatch": {"goalId": "ai-eng", "confidence": 0.9}})).unwrap();
        assert_eq!(t["mode"], "template"); assert_eq!(t["goalId"], "ai-eng");
        let r = normalize_interpretation(json!({"mode": "template", "goalId": "ai-eng", "rationale": "Fits your wish."})).unwrap();
        assert_eq!(reasons_of(&r), vec!["Fits your wish."]);
        assert_eq!(reasons_of(&json!({"mode": "template", "goalId": "ai-eng"})).len(), 1); // never an error
        assert!(normalize_interpretation(json!([1])).is_err());
    }

    #[test]
    fn career_wishes_are_detected_in_any_field() {
        for t in ["I want to become a cook", "i'd like to be a nurse", "I want to work as an electrician", "thinking about a career change to teaching", "I want to switch to a new career", "I want to move into nursing", "retrain as a plumber", "I want to be a pilot"] {
            assert!(wants_career(&t.to_lowercase()), "{t}");
        }
        for t in ["what should I do next", "I only have 4 hours a week", "drop Jenkins", "I want to learn Docker", "explain why Kubernetes is in my path", "change my pace to 10 hours"] {
            assert!(!wants_career(&t.to_lowercase()), "{t}");
        }
        assert_eq!(occupation("I would like to retrain as a plumber."), "plumber");
    }

    fn cat() -> Catalog {
        let skills: Vec<Value> = serde_json::from_str(include_str!("../seed/skills.json")).unwrap();
        let mut c = Catalog::default();
        for s in skills { let id = s["id"].as_i64().unwrap(); c.skills.insert(id, Skill { id, name: s["name"].as_str().unwrap().into(), parent_id: s["parent_id"].as_i64(), custom: false }); }
        c.goals = serde_json::from_str(include_str!("../seed/goals.json")).unwrap();
        c
    }
    fn careers() -> Vec<Career> {
        let v: Vec<Value> = serde_json::from_str(include_str!("../seed/careers.json")).unwrap();
        v.iter().map(|c| Career { id: c["id"].as_str().unwrap().into(), title: c["title"].as_str().unwrap().into(), theme: c["theme"].as_str().unwrap().into(), capstone: c["capstone"].as_str().unwrap().into(),
            keywords: serde_json::from_value(c["keywords"].clone()).unwrap(), skills: c["skills"].as_array().unwrap().clone(), content: c["content"].clone() }).collect()
    }
    fn user() -> User { User { id: "u".into(), name: "T".into(), role_id: Some("frontend-eng".into()), years: 5, skills: [(7, UserSkill { level: 4, years: 5 })].into(), goal: None, done: Default::default(), changes: vec![] } }

    #[test]
    fn cook_maps_to_curated_blueprint_with_verified_videos() {
        let (cat, careers, u) = (cat(), careers(), user());
        let c = Ctx { cat: &cat, user: &u, careers: &careers, themes: &[], now: 0 };
        let r = rules_interpret(&c, "I want to become a cook", false);
        let p = r.custom.expect("custom plan");
        assert_eq!(p["title"], "Professional Cook");
        assert_eq!(p["theme"], "cook");
        assert_eq!(p["generic"], false);
        assert!(p["content"]["videos"].as_array().unwrap().iter().all(|v| v["youtubeId"].as_str().map_or(false, crate::youtube::valid_id)));
    }

    #[test]
    fn unknown_career_gets_generic_plan_with_resolvable_queries() {
        let (cat, careers, u) = (cat(), careers(), user());
        let c = Ctx { cat: &cat, user: &u, careers: &careers, themes: &[], now: 0 };
        let p = rules_interpret(&c, "I want to become a beekeeper", false).custom.unwrap();
        assert_eq!(p["title"], "Beekeeper");
        assert_eq!(p["generic"], true);
        assert!(p["content"]["videos"][0]["query"].as_str().unwrap().contains("beekeeper"));
    }

    #[test]
    fn tech_wish_matches_a_template() {
        let (cat, careers, u) = (cat(), careers(), user());
        let c = Ctx { cat: &cat, user: &u, careers: &careers, themes: &[], now: 0 };
        let r = rules_interpret(&c, "I want to build AI products using my frontend background", false);
        assert_eq!(r.goal_id.as_deref(), Some("ai-eng"));
        assert!(r.confidence > 0.4 && r.custom.is_none());
    }

    #[test]
    fn extract_json_tolerates_prose_and_fences() {
        let v = extract_json("Sure!\n```json\n{\"a\": 1}\n```").unwrap();
        assert_eq!(v["a"], 1);
        assert!(extract_json("no json here").is_none());
    }

    #[test]
    fn debug_output_never_contains_the_key() {
        let cfg = AiConfig { provider: "openai".into(), base_url: "http://x".into(), api_key: Some("sk-secret-123".into()), model: "m".into(), timeout_secs: 5, json_mode: true };
        assert!(!format!("{cfg:?}").contains("sk-secret"));
    }

    #[tokio::test]
    async fn without_a_key_the_agent_falls_back_and_says_why() {
        let (cat, careers, u) = (cat(), careers(), user());
        let c = Ctx { cat: &cat, user: &u, careers: &careers, themes: &[], now: 0 };
        let agent = Agent::new(AiConfig { provider: "openai".into(), base_url: "http://127.0.0.1:1".into(), api_key: None, model: "m".into(), timeout_secs: 2, json_mode: true });
        let r = agent.interpret_goal(&c, "I want to become a cook", false).await;
        assert_eq!(r.source, "fallback");
        assert!(r.error.unwrap().contains("not configured"));
    }

    #[tokio::test]
    async fn unreachable_model_retries_then_falls_back() {
        let (cat, careers, u) = (cat(), careers(), user());
        let c = Ctx { cat: &cat, user: &u, careers: &careers, themes: &[], now: 0 };
        let agent = Agent::new(AiConfig { provider: "openai".into(), base_url: "http://127.0.0.1:1".into(), api_key: Some("k".into()), model: "m".into(), timeout_secs: 2, json_mode: true });
        let r = agent.interpret_goal(&c, "I want to become a cook", false).await;
        assert_eq!(r.source, "fallback");
        assert!(r.error.unwrap().contains("unreachable"));
        assert!(r.data.custom.is_some());
    }
}

