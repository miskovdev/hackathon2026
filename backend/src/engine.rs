//! Domain logic: skill profile → gap analysis → learning path → progress.
//! Pure functions over `Catalog` + `User` (no I/O), so everything here is unit-testable.
//! Every mutation that changes remaining work goes through `mutate`, which records a plan diff
//! so the UI can answer "what happens if the path changes?".
use crate::model::*;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const DAY: i64 = 86_400_000;
const BASE_HOURS: [i64; 6] = [0, 2, 4, 6, 9, 12];
const HEAVY: [i64; 10] = [88, 71, 1574, 152, 1319, 385, 17, 177, 179, 612];
const LIGHT: [i64; 6] = [256, 233, 74, 225, 21, 23];
const CATS: [(&str, &[i64]); 6] = [
    ("infra", &[177, 13, 17, 204, 1183, 1285]),
    ("data", &[92, 505, 19, 315, 179, 173, 167]),
    ("ai", &[1336, 559, 1319, 612, 385, 1628, 1226]),
    ("process", &[60, 231, 232]),
    ("test", &[386, 452, 378, 150]),
    ("design", &[78, 22, 21]),
];
// (label, type, description) for levels 1..=5
const STEP_TEXT: [(&str, &str, &str); 5] = [
    ("Get oriented", "read", "Skim the docs map, set up a sandbox and name the 5 core concepts in your own words."),
    ("Fundamentals", "watch", "Follow a structured tutorial end to end and keep a cheat sheet of what surprised you."),
    ("Apply it to a real task", "build", "Implement a small feature in a real codebase and get it reviewed."),
    ("Production-grade", "build", "Add tests, observability and error handling; cover the failure cases."),
    ("Lead with it", "review", "Write a short design doc or teach a session; review other people’s work here."),
];
const CUSTOM_STEP: [(&str, &str, &str); 5] = [
    ("Get oriented", "read", "Learn the vocabulary and watch an expert do it from start to finish."),
    ("Fundamentals", "watch", "Practise the basic technique little and often; keep notes on what goes wrong."),
    ("Apply it for real", "build", "Use it in a real situation and ask someone experienced for honest feedback."),
    ("Consistent quality", "build", "Repeat it under time pressure and to a standard; fix your recurring mistakes."),
    ("Teach or lead", "review", "Coach a beginner or run it for a group — teaching exposes the gaps."),
];
fn cat_text(cat: &str, level: i64) -> Option<&'static str> {
    Some(match (cat, level) {
        ("infra", 3) => "Provision or deploy a small service end to end, tear it down and redo it from code.",
        ("infra", 4) => "Harden it: secrets, rollbacks, monitoring and a runbook for when it breaks.",
        ("data", 3) => "Answer three real questions from a messy dataset and explain your trade-offs.",
        ("data", 4) => "Make it repeatable: tests on the data, performance tuning and documented assumptions.",
        ("ai", 3) => "Build a tiny prototype and evaluate it on 10 test cases — note where it fails.",
        ("ai", 4) => "Add evals, guardrails and a graceful fallback for when the model call fails.",
        ("process", 3) => "Run it with your team for one real cycle and collect feedback.",
        ("process", 4) => "Adapt it to your team’s context and coach someone else through it.",
        ("test", 3) => "Cover one real feature with automated checks and run them in CI.",
        ("test", 4) => "Stabilise flaky checks, add reporting and agree a quality bar with the team.",
        ("design", 3) => "Rebuild one real screen from a reference, matching spacing and every state.",
        ("design", 4) => "Make it systematic: tokens, accessibility pass and responsive behaviour.",
        _ => return None,
    })
}

pub fn is_custom(id: i64) -> bool { id >= 90_000 }
fn lc_cmp(a: &str, b: &str) -> std::cmp::Ordering { a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)) }

/* ───────── skill graph helpers ───────── */
impl Catalog {
    pub fn name(&self, id: i64) -> String { self.skills.get(&id).map(|s| s.name.clone()).unwrap_or_else(|| format!("#{id}")) }
    /// root first … leaf last
    pub fn chain(&self, id: i64) -> Vec<&Skill> {
        let mut out = vec![];
        let mut cur = self.skills.get(&id);
        while let Some(s) = cur {
            out.push(s);
            if out.len() > 24 { break; }
            cur = s.parent_id.and_then(|p| self.skills.get(&p));
        }
        out.reverse();
        out
    }
    pub fn root(&self, id: i64) -> Option<&Skill> { self.chain(id).into_iter().next() }
    pub fn children(&self, id: i64) -> Vec<&Skill> { self.skills.values().filter(|s| !s.custom && s.parent_id == Some(id)).collect() }
    pub fn goal(&self, id: &str) -> Option<&GoalTpl> { self.goals.iter().find(|g| g.id == id) }
    pub fn track_label(&self, t: &str) -> String { self.tracks.get(t).cloned().unwrap_or_else(|| t.to_string()) }
    pub fn find_skill_by_text(&self, text: &str) -> Option<&Skill> {
        let t = format!(" {} ", text.to_lowercase());
        self.skills.values().filter(|s| contains_word(&t, &s.name.to_lowercase())).max_by_key(|s| s.name.chars().count())
    }
}
fn contains_word(t: &str, name: &str) -> bool {
    if name.is_empty() { return false; }
    let ok = |c: Option<char>| c.map_or(true, |c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '+' || c == '#'));
    let mut start = 0;
    while let Some(i) = t[start..].find(name) {
        let a = start + i;
        let b = a + name.len();
        if ok(t[..a].chars().next_back()) && ok(t[b..].chars().next()) { return true; }
        start = a + t[a..].chars().next().map_or(1, |c| c.len_utf8());
    }
    false
}
pub fn level(u: &User, id: i64) -> i64 { u.skills.get(&id).map_or(0, |s| s.level) }

/* ───────── effort model ───────── */
fn cat_of(c: &Catalog, id: i64) -> &'static str {
    let mut chain = c.chain(id);
    chain.reverse(); // leaf first
    for s in chain {
        for (cat, ids) in CATS.iter() {
            if ids.contains(&s.id) { return cat; }
        }
    }
    "default"
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    pub skill_id: Option<i64>,
    pub level: i64,
    pub skill_name: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub desc: String,
    pub hours: i64,
    pub phase: i64,
    pub done: bool,
    pub done_at: Option<i64>,
    pub known: bool,
    pub todo: bool,
    pub next: bool,
}

pub fn make_step(c: &Catalog, skill_id: i64, level: i64) -> Step {
    let custom = is_custom(skill_id);
    let (label, kind, desc0) = (if custom { CUSTOM_STEP } else { STEP_TEXT })[(level.clamp(1, 5) - 1) as usize];
    let cat = if custom { "custom" } else { cat_of(c, skill_id) };
    let desc = cat_text(cat, level).unwrap_or(desc0);
    let mult = if HEAVY.contains(&skill_id) { 1.4 } else if LIGHT.contains(&skill_id) { 0.7 } else { 1.0 };
    Step {
        id: format!("{skill_id}:{level}"), skill_id: Some(skill_id), level, skill_name: c.name(skill_id),
        label: label.into(), kind: kind.into(), desc: desc.into(),
        hours: ((BASE_HOURS[level.clamp(1, 5) as usize] as f64 * mult).round() as i64).max(1),
        phase: if level <= 2 { 1 } else if level == 3 { 2 } else { 3 },
        done: false, done_at: None, known: false, todo: false, next: false,
    }
}

/* ───────── gap analysis ───────── */
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub id: i64,
    pub name: String,
    pub have: i64,
    pub need: i64,
    pub delta: i64,
    pub status: String, // met | upgrade | missing
    pub chain: Vec<String>,
}

pub fn gaps(c: &Catalog, u: &User) -> Vec<Gap> {
    let Some(g) = &u.goal else { return vec![] };
    let mut out: Vec<Gap> = g.targets.iter().map(|(&id, &need)| {
        let have = level(u, id);
        Gap {
            id, name: c.name(id), have, need, delta: (need - have).max(0),
            status: if have >= need { "met" } else if have > 0 { "upgrade" } else { "missing" }.into(),
            chain: c.chain(id).iter().map(|s| s.name.clone()).collect(),
        }
    }).collect();
    out.sort_by(|a, b| b.delta.cmp(&a.delta).then_with(|| lc_cmp(&a.name, &b.name)));
    out
}

pub fn fit(u: &User, targets: &BTreeMap<i64, i64>) -> i64 {
    let need: i64 = targets.values().sum::<i64>().max(1);
    let have: i64 = targets.iter().map(|(&id, &n)| level(u, id).min(n)).sum();
    ((have as f64 / need as f64) * 100.0).round() as i64
}
pub fn estimate_hours(c: &Catalog, u: &User, targets: &BTreeMap<i64, i64>) -> i64 {
    let mut h = 0;
    for (&id, &need) in targets {
        for l in (level(u, id) + 1)..=need { h += make_step(c, id, l).hours; }
    }
    h
}

/* ───────── learning path ───────── */
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub steps: Vec<Step>,
    pub next_id: Option<String>,
    pub remaining: i64,
    pub done_hours: i64,
    pub total_hours: i64,
    pub pct: i64,
    pub pace: i64,
    pub weeks: i64,
    pub eta: i64,
    pub todo_count: usize,
    pub done_count: usize,
}
impl Plan {
    pub fn empty(now: i64) -> Plan {
        Plan { steps: vec![], next_id: None, remaining: 0, done_hours: 0, total_hours: 0, pct: 100, pace: 6, weeks: 0, eta: now, todo_count: 0, done_count: 0 }
    }
    pub fn todo(&self) -> impl Iterator<Item = &Step> { self.steps.iter().filter(|s| s.todo) }
    pub fn done(&self) -> impl Iterator<Item = &Step> { self.steps.iter().filter(|s| s.done) }
    pub fn next(&self) -> Option<&Step> { self.next_id.as_ref().and_then(|id| self.steps.iter().find(|s| &s.id == id)) }
}

pub fn plan(c: &Catalog, u: &User, now: i64) -> Plan {
    let Some(g) = &u.goal else { return Plan::empty(now) };
    let mut steps: Vec<Step> = vec![];
    for (&sid, &need) in &g.targets {
        let base = g.baseline.get(&sid).copied().unwrap_or_else(|| level(u, sid));
        for l in (base + 1)..=need { steps.push(make_step(c, sid, l)); }
    }
    let depth = |id: i64| c.chain(id).len();
    steps.sort_by(|a, b| {
        let (ai, bi) = (a.skill_id.unwrap_or(0), b.skill_id.unwrap_or(0));
        a.phase.cmp(&b.phase)
            .then_with(|| depth(ai).cmp(&depth(bi)))
            .then_with(|| g.targets[&bi].cmp(&g.targets[&ai]))
            .then_with(|| lc_cmp(&a.skill_name, &b.skill_name))
            .then_with(|| a.level.cmp(&b.level))
    });
    let tpl_cap = g.template_id.as_deref().and_then(|t| c.goal(t)).map(|t| t.capstone.clone());
    steps.push(Step {
        id: "cap".into(), skill_id: None, level: 0, skill_name: "Capstone".into(), label: "Capstone".into(), kind: "build".into(),
        desc: g.capstone.clone().or(tpl_cap).unwrap_or_else(|| "Combine what you learned into one working deliverable and demo it.".into()),
        hours: 12, phase: 4, done: false, done_at: None, known: false, todo: false, next: false,
    });
    let mut next_id: Option<String> = None;
    for s in steps.iter_mut() {
        let d = u.done.get(&s.id);
        s.done = d.is_some();
        s.done_at = d.map(|d| d.at);
        s.known = !s.done && s.skill_id.map_or(false, |id| level(u, id) >= s.level);
        s.todo = !s.done && !s.known;
        if s.todo && next_id.is_none() { next_id = Some(s.id.clone()); s.next = true; }
    }
    let remaining: i64 = steps.iter().filter(|s| s.todo).map(|s| s.hours).sum();
    let done_h: i64 = steps.iter().filter(|s| s.done).map(|s| s.hours).sum();
    let pace = g.pace.max(1);
    let weeks = (remaining as f64 / pace as f64).ceil() as i64;
    let total = remaining + done_h;
    Plan {
        next_id, remaining, done_hours: done_h, total_hours: total,
        pct: if total > 0 { ((done_h as f64 / total as f64) * 100.0).round() as i64 } else { 100 },
        pace, weeks, eta: now + weeks * 7 * DAY,
        todo_count: steps.iter().filter(|s| s.todo).count(), done_count: steps.iter().filter(|s| s.done).count(),
        steps,
    }
}

/* ───────── mutations with diff tracking ───────── */
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRef { pub id: String, pub skill_name: String, pub level: i64, pub hours: i64 }
impl From<&Step> for StepRef {
    fn from(s: &Step) -> Self { StepRef { id: s.id.clone(), skill_name: s.skill_name.clone(), level: s.level, hours: s.hours } }
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub added: Vec<StepRef>,
    pub removed: Vec<StepRef>,
    pub hours_delta: i64,
    pub weeks_delta: i64,
    pub kept_done: i64,
    pub retired_done: i64,
    pub summary: String,
}

pub fn diff(a: &Plan, b: &Plan) -> Diff {
    let ia: HashSet<&str> = a.todo().map(|s| s.id.as_str()).collect();
    let ib: HashSet<&str> = b.todo().map(|s| s.id.as_str()).collect();
    let all_b: HashSet<&str> = b.steps.iter().map(|s| s.id.as_str()).collect();
    let mut d = Diff {
        added: b.todo().filter(|s| !ia.contains(s.id.as_str())).map(StepRef::from).collect(),
        removed: a.todo().filter(|s| !ib.contains(s.id.as_str())).map(StepRef::from).collect(),
        hours_delta: b.remaining - a.remaining,
        weeks_delta: b.weeks - a.weeks,
        kept_done: b.done_count as i64,
        retired_done: a.done().filter(|s| !all_b.contains(s.id.as_str())).count() as i64,
        summary: String::new(),
    };
    d.summary = describe_diff(&d);
    d
}

pub fn describe_diff(d: &Diff) -> String {
    let mut p: Vec<String> = vec![];
    let plural = |n: usize| if n > 1 { "s" } else { "" };
    if !d.added.is_empty() { p.push(format!("+{} step{}", d.added.len(), plural(d.added.len()))); }
    if !d.removed.is_empty() { p.push(format!("−{} step{}", d.removed.len(), plural(d.removed.len()))); }
    if d.hours_delta != 0 || p.is_empty() {
        p.push(format!("{}{} h", if d.hours_delta >= 0 { "+" } else { "−" }, d.hours_delta.abs()));
    }
    if d.weeks_delta != 0 {
        p.push(format!("ETA {}{} wk", if d.weeks_delta > 0 { "+" } else { "−" }, d.weeks_delta.abs()));
    }
    p.join(" · ")
}

pub fn mutate<F: FnOnce(&mut User)>(c: &Catalog, u: &mut User, now: i64, label: String, f: F) -> Option<Diff> {
    let before = u.goal.as_ref().map(|_| plan(c, u, now));
    f(u);
    let after = u.goal.as_ref().map(|_| plan(c, u, now));
    let d = diff(&before?, &after?);
    u.changes.insert(0, Change {
        at: now, label, summary: d.summary.clone(),
        added: d.added.iter().map(|s| format!("{} L{}", s.skill_name, s.level)).collect(),
        removed: d.removed.iter().map(|s| format!("{} L{}", s.skill_name, s.level)).collect(),
    });
    u.changes.truncate(12);
    Some(d)
}

/// What would change if `f` were applied — nothing is persisted.
pub fn preview<F: FnOnce(&mut User)>(c: &Catalog, u: &User, now: i64, f: F) -> Option<Diff> {
    u.goal.as_ref()?;
    let mut clone = u.clone();
    let before = plan(c, &clone, now);
    f(&mut clone);
    Some(diff(&before, &plan(c, &clone, now)))
}

pub fn apply_goal(c: &Catalog, u: &mut User, now: i64, g: &GoalInput) {
    let baseline: BTreeMap<i64, i64> = g.targets.keys().map(|&id| (id, level(u, id))).collect();
    u.goal = Some(Goal {
        kind: g.kind.clone().unwrap_or_else(|| "custom".into()),
        template_id: g.template_id.clone(), title: g.title.clone(),
        direction: g.direction.clone().unwrap_or_else(|| "custom".into()),
        track: g.track.clone(), from_role: u.role_id.clone(),
        targets: g.targets.iter().map(|(&k, &v)| (k, v.clamp(1, 5))).collect(), baseline,
        pace: g.pace.unwrap_or(6).clamp(1, 40), created_at: now, capstone: g.capstone.clone(),
        theme: g.theme.clone().or_else(|| g.template_id.as_deref().and_then(|t| c.goal(t)).map(|t| t.theme.clone())).unwrap_or_else(|| "focus".into()),
        content: g.content.clone(),
    });
    let d = diff(&Plan::empty(now), &plan(c, u, now));
    u.changes = vec![Change { at: now, label: format!("Goal set: {}", g.title), summary: d.summary, added: vec![], removed: vec![] }];
}

/// Where a skill's path should start from. Finished steps are history we promised to keep, so if the person
/// completed steps for this skill the baseline sits just below the lowest of them; otherwise it is the current level.
fn natural_baseline(u: &User, id: i64) -> i64 {
    let cur = level(u, id);
    let min_done = u.done.keys().filter_map(|k| {
        let (s, l) = k.split_once(':')?;
        if s.parse::<i64>().ok()? == id { l.parse::<i64>().ok() } else { None }
    }).min();
    match min_done { Some(l) => (l - 1).min(cur).max(0), None => cur }
}

fn goal_mut(u: &mut User) -> &mut Goal { u.goal.as_mut().expect("goal required") }

// Raw edits shared by `mutate` (apply) and `preview`, so a preview always equals what applying would do.
pub fn apply_add(u: &mut User, id: i64, lvl: i64) {
    let base = natural_baseline(u, id);
    let g = goal_mut(u);
    g.baseline.insert(id, base);
    g.targets.insert(id, lvl.clamp(1, 5));
}
pub fn apply_remove(u: &mut User, id: i64) { let g = goal_mut(u); g.targets.remove(&id); g.baseline.remove(&id); }
pub fn apply_pace(u: &mut User, h: i64) { goal_mut(u).pace = h.clamp(1, 40); }

pub fn set_target(c: &Catalog, u: &mut User, now: i64, id: i64, lvl: i64) -> Option<Diff> {
    mutate(c, u, now, format!("Target {} → L{}", c.name(id), lvl), |u| {
        let base = natural_baseline(u, id);
        let g = goal_mut(u);
        if !g.targets.contains_key(&id) { g.baseline.insert(id, base); }
        g.targets.insert(id, lvl.clamp(1, 5));
    })
}
pub fn add_target(c: &Catalog, u: &mut User, now: i64, id: i64, lvl: i64) -> Option<Diff> {
    mutate(c, u, now, format!("Added {}", c.name(id)), |u| apply_add(u, id, lvl))
}
pub fn remove_target(c: &Catalog, u: &mut User, now: i64, id: i64) -> Option<Diff> {
    mutate(c, u, now, format!("Removed {}", c.name(id)), |u| apply_remove(u, id))
}
pub fn set_pace(c: &Catalog, u: &mut User, now: i64, h: i64) -> Option<Diff> {
    let h = h.clamp(1, 40);
    mutate(c, u, now, format!("Pace → {h} h/week"), |u| apply_pace(u, h))
}
pub fn reset_targets(c: &Catalog, u: &mut User, now: i64) -> Option<Diff> {
    let tpl = u.goal.as_ref().and_then(|g| g.template_id.clone()).and_then(|t| c.goal(&t).cloned());
    mutate(c, u, now, "Reset to template".into(), |u| {
        let Some(t) = tpl else { return };
        let base: BTreeMap<i64, i64> = t.skills.keys().map(|&id| (id, u.goal.as_ref().and_then(|g| g.baseline.get(&id).copied()).unwrap_or_else(|| natural_baseline(u, id)))).collect();
        let g = goal_mut(u);
        g.targets = t.skills.clone();
        g.baseline = base;
    })
}

/* ───────── profile ───────── */
pub fn set_skill(u: &mut User, id: i64, lvl: Option<i64>, years: Option<i64>) {
    let cur = u.skills.get(&id).cloned().unwrap_or(UserSkill { level: 0, years: 0 });
    let next = UserSkill { level: lvl.unwrap_or(cur.level).clamp(0, 5), years: years.unwrap_or(cur.years).max(0) };
    if next.level <= 0 { u.skills.remove(&id); } else { u.skills.insert(id, next); }
}
/// Change a level; if the user has a goal the change is tracked as a plan diff.
pub fn set_skill_level(c: &Catalog, u: &mut User, now: i64, id: i64, lvl: i64) -> Option<Diff> {
    if u.goal.is_some() { mutate(c, u, now, format!("{} set to L{} in profile", c.name(id), lvl), |u| set_skill(u, id, Some(lvl), None)) }
    else { set_skill(u, id, Some(lvl), None); None }
}
pub fn remove_skill(c: &Catalog, u: &mut User, now: i64, id: i64) -> Option<Diff> {
    if u.goal.is_some() { mutate(c, u, now, format!("{} removed from profile", c.name(id)), |u| set_skill(u, id, Some(0), None)) }
    else { set_skill(u, id, Some(0), None); None }
}

/* ───────── progress ───────── */
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelUp { pub skill: String, pub level: i64 }
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToggleResult {
    pub undone: bool,
    pub step: StepRef,
    pub level_up: Option<LevelUp>,
    pub next: Option<StepRef>,
    pub finished: bool,
}

pub fn toggle_step(c: &Catalog, u: &mut User, now: i64, step_id: &str, at: i64) -> Option<ToggleResult> {
    let p = plan(c, u, now);
    let step = p.steps.iter().find(|s| s.id == step_id)?.clone();
    if step.done {
        u.done.remove(step_id);
        if let Some(sid) = step.skill_id {
            if level(u, sid) >= step.level {
                let base = u.goal.as_ref().and_then(|g| g.baseline.get(&sid).copied()).unwrap_or(0);
                set_skill(u, sid, Some(base.max(step.level - 1)), None);
            }
        }
        return Some(ToggleResult { undone: true, step: (&step).into(), level_up: None, next: None, finished: false });
    }
    u.done.insert(step_id.to_string(), Done { at, hours: step.hours, label: format!("{} — {}", step.skill_name, step.label) });
    let mut level_up = None;
    if let Some(sid) = step.skill_id {
        if level(u, sid) < step.level {
            set_skill(u, sid, Some(step.level), None);
            level_up = Some(LevelUp { skill: step.skill_name.clone(), level: step.level });
        }
    }
    let after = plan(c, u, now);
    Some(ToggleResult { undone: false, step: (&step).into(), level_up, next: after.next().map(StepRef::from), finished: after.next_id.is_none() })
}

pub fn weekly_hours(u: &User, now: i64, weeks: usize) -> Vec<i64> {
    let mut out = vec![0; weeks];
    for d in u.done.values() {
        let w = (now - d.at).div_euclid(7 * DAY);
        if w >= 0 && (w as usize) < weeks { out[weeks - 1 - w as usize] += d.hours; }
    }
    out
}

/* ───────── goal flow ───────── */
pub fn direction_for(u: &User, c: &Catalog, goal: &GoalTpl) -> &'static str {
    let cur = u.role_id.as_deref().and_then(|r| c.goal(r));
    if goal.kind == "stack" { return "newstack"; }
    if goal.kind == "project" { return "project"; }
    let Some(cur) = cur else { return "horizontal" };
    if goal.track == cur.track || goal.ladder.as_deref() == Some("management") { "vertical" } else { "horizontal" }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalOption { pub goal: GoalTpl, pub fit: i64, pub hours: i64, pub transfers: Vec<String> }

pub fn goal_options(c: &Catalog, u: &User, dir: &str) -> Vec<GoalOption> {
    let cur = u.role_id.as_deref().and_then(|r| c.goal(r));
    let roles = c.goals.iter().filter(|g| g.kind == "role" && Some(g.id.as_str()) != u.role_id.as_deref());
    let list: Vec<&GoalTpl> = match dir {
        "vertical" => roles.filter(|g| match cur {
            Some(cur) => (g.track == cur.track && g.rank > cur.rank) || (g.ladder.as_deref() == Some("management") && cur.ladder.as_deref() != Some("management")),
            None => g.rank >= 3,
        }).collect(),
        "horizontal" => roles.filter(|g| g.ladder.as_deref() != Some("management") && match cur {
            Some(cur) => g.track != cur.track && (g.rank - cur.rank).abs() <= 1,
            None => true,
        }).collect(),
        "newstack" => c.goals.iter().filter(|g| g.kind == "stack").collect(),
        _ => c.goals.iter().filter(|g| g.kind == "project").collect(),
    };
    let mut out: Vec<GoalOption> = list.into_iter().map(|g| GoalOption {
        fit: fit(u, &g.skills), hours: estimate_hours(c, u, &g.skills),
        transfers: g.skills.keys().filter(|&&id| level(u, id) > 0).take(4).map(|&id| c.name(id)).collect(),
        goal: g.clone(),
    }).collect();
    out.sort_by(|a, b| b.fit.cmp(&a.fit));
    out
}

/* ───────── recommendations (scoring) ───────── */
pub struct RecCtx { gap_delta: HashMap<i64, i64>, targets: HashSet<i64>, track: Option<String>, track_label: Option<String> }
pub fn rec_ctx(c: &Catalog, u: &User) -> RecCtx {
    let g = u.goal.as_ref();
    RecCtx {
        gap_delta: gaps(c, u).into_iter().filter(|x| x.delta > 0).map(|x| (x.id, x.delta)).collect(),
        targets: g.map(|g| g.targets.keys().copied().collect()).unwrap_or_default(),
        track: g.and_then(|g| g.track.clone()),
        track_label: g.and_then(|g| g.track.as_ref().map(|t| c.track_label(t))),
    }
}
/// Returns None when the item must be excluded (a skill filter is set and the item doesn't cover it).
pub fn rec_score(ctx: &RecCtx, c: &Catalog, filter: Option<i64>, skills: &[i64], tags: &[String]) -> Option<(f64, Vec<String>)> {
    if let Some(f) = filter { if !skills.contains(&f) { return None; } }
    let (mut s, mut why) = (0.0, vec![]);
    for &id in skills {
        if filter.map_or(false, |f| f != id) { continue; }
        if let Some(d) = ctx.gap_delta.get(&id) { s += 3.0 + *d as f64 * 0.3; why.push(c.name(id)); }
        else if ctx.targets.contains(&id) { s += 1.0; why.push(c.name(id)); }
    }
    if let Some(t) = &ctx.track {
        if tags.iter().any(|x| x == t) { s += 2.0; if why.is_empty() { why.push(format!("{} track", ctx.track_label.clone().unwrap_or_default())); } }
    }
    if tags.iter().any(|x| x == "all") { s += 0.5; }
    Some((s, why))
}

/* ───────── users ───────── */
pub fn new_user(c: &Catalog, id: String, name: String, role_id: Option<String>, years: i64, seed_skills: bool) -> User {
    let mut u = User { id, name, role_id: role_id.clone(), years, skills: BTreeMap::new(), goal: None, done: BTreeMap::new(), changes: vec![] };
    if seed_skills {
        if let Some(t) = role_id.as_deref().and_then(|r| c.goal(r)) {
            for (&id, &lv) in &t.skills { set_skill(&mut u, id, Some(lv), Some(((years as f64 / 2.0).round() as i64).max(1))); }
        }
    }
    u
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn catalog() -> Catalog {
        let skills: Vec<serde_json::Value> = serde_json::from_str(include_str!("../seed/skills.json")).unwrap();
        let goals: Vec<GoalTpl> = serde_json::from_str(include_str!("../seed/goals.json")).unwrap();
        let mut c = Catalog::default();
        for s in skills {
            let id = s["id"].as_i64().unwrap();
            c.skills.insert(id, Skill { id, name: s["name"].as_str().unwrap().into(), parent_id: s["parent_id"].as_i64(), custom: false });
        }
        c.goals = goals;
        c.tracks.insert("ai".into(), "AI & ML".into());
        c
    }
    fn maya(c: &Catalog) -> (User, i64) {
        let now = 1_800_000_000_000;
        let mut u = new_user(c, "u-maya".into(), "Maya".into(), Some("frontend-eng".into()), 6, false);
        for (id, l, y) in [(7, 4, 6), (26, 4, 4), (9, 4, 5), (33, 3, 3), (21, 4, 6), (22, 4, 6), (233, 4, 6), (377, 3, 4), (13, 2, 1), (75, 2, 1), (256, 4, 5), (14, 2, 1), (92, 2, 2), (452, 3, 3)] {
            set_skill(&mut u, id, Some(l), Some(y));
        }
        let t = c.goal("ai-eng").unwrap();
        apply_goal(c, &mut u, now, &GoalInput { kind: Some("role".into()), template_id: Some("ai-eng".into()), title: t.title.clone(), direction: Some("horizontal".into()), track: t.track.clone(), targets: t.skills.clone(), pace: Some(8), capstone: None, theme: None, content: None });
        (u, now)
    }

    #[test]
    fn effort_model_scales_heavy_and_light_skills() {
        let c = catalog();
        assert_eq!(make_step(&c, 7, 3).hours, 6);        // default
        assert_eq!(make_step(&c, 17, 5).hours, 17);      // heavy: 12 * 1.4 = 16.8
        assert_eq!(make_step(&c, 233, 1).hours, 1);      // light: 2 * 0.7 = 1.4
        assert_eq!(make_step(&c, 233, 4).hours, 6);      // light: 9 * 0.7 = 6.3
        assert_eq!(make_step(&c, 7, 1).phase, 1);
        assert_eq!(make_step(&c, 7, 3).phase, 2);
        assert_eq!(make_step(&c, 7, 5).phase, 3);
    }

    #[test]
    fn plan_always_ends_with_capstone_and_picks_a_next_step() {
        let c = catalog();
        let (u, now) = maya(&c);
        let p = plan(&c, &u, now);
        assert_eq!(p.steps.last().unwrap().id, "cap");
        assert!(p.next().is_some());
        assert!(p.remaining > 0 && p.pct == 0 && p.weeks >= 1);
        // phases are non-decreasing
        assert!(p.steps.windows(2).all(|w| w[0].phase <= w[1].phase));
    }

    #[test]
    fn skills_already_at_level_are_known_not_todo() {
        let c = catalog();
        let (u, now) = maya(&c);
        let p = plan(&c, &u, now);
        // Maya's baseline equals her current level, so steps start above it: no step at/below current level
        for s in p.steps.iter().filter(|s| s.skill_id.is_some()) { assert!(s.level > *u.goal.as_ref().unwrap().baseline.get(&s.skill_id.unwrap()).unwrap_or(&0)); }
    }

    #[test]
    fn completing_a_step_raises_the_profile_level_and_undo_restores_it() {
        let c = catalog();
        let (mut u, now) = maya(&c);
        let first = plan(&c, &u, now).next().unwrap().clone();
        let sid = first.skill_id.unwrap();
        let before = level(&u, sid);
        let r = toggle_step(&c, &mut u, now, &first.id, now).unwrap();
        assert!(!r.undone && r.level_up.is_some());
        assert_eq!(level(&u, sid), first.level);
        let r2 = toggle_step(&c, &mut u, now, &first.id, now).unwrap();
        assert!(r2.undone);
        assert_eq!(level(&u, sid), before);
    }

    #[test]
    fn removing_a_target_shrinks_the_path_and_is_logged_but_keeps_finished_steps() {
        let c = catalog();
        let (mut u, now) = maya(&c);
        let p = plan(&c, &u, now);
        let first = p.next().unwrap().clone();
        toggle_step(&c, &mut u, now, &first.id, now);
        let victim = *u.goal.as_ref().unwrap().targets.keys().find(|&&id| Some(id) != first.skill_id && level(&u, id) < u.goal.as_ref().unwrap().targets[&id]).unwrap();
        let prev = preview(&c, &u, now, |c2| { let g = c2.goal.as_mut().unwrap(); g.targets.remove(&victim); g.baseline.remove(&victim); }).unwrap();
        let d = remove_target(&c, &mut u, now, victim).unwrap();
        assert_eq!(prev.hours_delta, d.hours_delta);          // preview == apply
        assert!(d.hours_delta < 0 && !d.removed.is_empty() && d.added.is_empty());
        assert_eq!(d.kept_done, 1);
        assert_eq!(u.changes[0].label, format!("Removed {}", c.name(victim)));
    }

    #[test]
    fn raising_pace_only_changes_the_eta() {
        let c = catalog();
        let (mut u, now) = maya(&c);
        let d = set_pace(&c, &mut u, now, 20).unwrap();
        assert!(d.weeks_delta < 0 && d.hours_delta == 0 && d.added.is_empty() && d.removed.is_empty());
        assert!(d.summary.contains("ETA −"));
    }

    #[test]
    fn adding_a_target_records_baseline_so_existing_skill_is_not_replanned() {
        let c = catalog();
        let (mut u, now) = maya(&c);
        let id = 26; // already L4 in profile
        let d = add_target(&c, &mut u, now, id, 3).unwrap();
        assert!(d.added.is_empty());
        assert_eq!(u.goal.as_ref().unwrap().baseline[&id], 4);
    }

    #[test]
    fn reset_to_template_keeps_finished_steps() {
        let c = catalog();
        let (mut u, now) = maya(&c);
        let p = plan(&c, &u, now);
        let first = p.next().unwrap().clone();
        toggle_step(&c, &mut u, now, &first.id, now);
        let sid = first.skill_id.unwrap();
        remove_target(&c, &mut u, now, sid);                  // drop the skill that has a finished step…
        reset_targets(&c, &mut u, now);                       // …and bring it back with the template
        let p2 = plan(&c, &u, now);
        assert!(p2.steps.iter().any(|s| s.id == first.id && s.done), "finished step must survive remove + reset");
        assert_eq!(p2.done_count, 1);
    }

    #[test]
    fn fit_and_estimate_are_consistent() {
        let c = catalog();
        let (u, _) = maya(&c);
        let t = &c.goal("ai-eng").unwrap().skills;
        let f = fit(&u, t);
        assert!((0..=100).contains(&f));
        assert!(estimate_hours(&c, &u, t) > 0);
        let all_met: BTreeMap<i64, i64> = [(7, 4)].into();
        assert_eq!(fit(&u, &all_met), 100);
    }

    #[test]
    fn goal_options_follow_direction_rules() {
        let c = catalog();
        let (u, _) = maya(&c);
        let up = goal_options(&c, &u, "vertical");
        assert!(up.iter().all(|o| o.goal.id != "frontend-eng" && (o.goal.track.as_deref() == Some("frontend") || o.goal.ladder.as_deref() == Some("management"))));
        let across = goal_options(&c, &u, "horizontal");
        assert!(across.iter().any(|o| o.goal.id == "ai-eng"));
        assert!(across.iter().all(|o| o.goal.track.as_deref() != Some("frontend")));
        assert!(goal_options(&c, &u, "newstack").iter().all(|o| o.goal.kind == "stack"));
        assert_eq!(direction_for(&u, &c, c.goal("ai-eng").unwrap()), "horizontal");
        assert_eq!(direction_for(&u, &c, c.goal("tech-lead").unwrap()), "vertical");
    }

    #[test]
    fn weekly_hours_buckets_by_week() {
        let c = catalog();
        let (mut u, now) = maya(&c);
        u.done.insert("a".into(), Done { at: now - DAY, hours: 4, label: "x".into() });
        u.done.insert("b".into(), Done { at: now - 8 * DAY, hours: 3, label: "y".into() });
        u.done.insert("c".into(), Done { at: now - 400 * DAY, hours: 9, label: "z".into() });
        let w = weekly_hours(&u, now, 6);
        assert_eq!(w[5], 4);
        assert_eq!(w[4], 3);
        assert_eq!(w.iter().sum::<i64>(), 7);
    }

    #[test]
    fn find_skill_by_text_uses_word_boundaries() {
        let c = catalog();
        assert!(c.find_skill_by_text("please drop kubernetes").map_or(false, |s| s.name.to_lowercase() == "kubernetes"));
        assert!(c.find_skill_by_text("maintain things").is_none() || c.find_skill_by_text("maintain things").unwrap().name.to_lowercase() != "ai");
    }

    #[test]
    fn custom_skills_use_the_generic_step_text() {
        let mut c = catalog();
        c.skills.insert(90001, Skill { id: 90001, name: "Knife skills".into(), parent_id: None, custom: true });
        let s = make_step(&c, 90001, 3);
        assert_eq!(s.label, "Apply it for real");
        assert_eq!(s.skill_name, "Knife skills");
    }
}
