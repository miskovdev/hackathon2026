/* Engine: pure-ish domain logic. Skill profile → gap analysis → learning path → progress.
   Every mutation that changes the remaining work goes through E.mutate(), which records a
   plan diff so the UI can answer “what happens if the path changes?”. */
(function () {
  const WP = (window.WP = window.WP || {});
  const E = (WP.engine = {});
  const byId = new Map(WP.SKILLS.map((s) => [s.id, s]));
  const DAY = 86400000;

  /* ───────── skill graph helpers ───────── */
  /* custom (off-graph) skills — created by the agent or by the user; ids start at 90001 */
  WP.customSkills = [];
  E.loadCustom = (list) => {
    for (const s of WP.customSkills) byId.delete(s.id);
    WP.customSkills = (list || []).map((s) => ({ ...s }));
    for (const s of WP.customSkills) byId.set(s.id, s);
  };
  E.registerCustom = (name) => {
    name = String(name).trim().replace(/\s+/g, ' ').slice(0, 60);
    const ex = WP.customSkills.find((s) => s.name.toLowerCase() === name.toLowerCase());
    if (ex) return ex.id;
    const id = Math.max(90000, ...WP.customSkills.map((s) => s.id)) + 1;
    const s = { id, name, parent_id: null, custom: true };
    WP.customSkills.push(s); byId.set(id, s);
    return id;
  };
  E.isCustom = (id) => +id >= 90000;
  E.skill = (id) => byId.get(+id);
  E.name = (id) => (byId.get(+id) ? byId.get(+id).name : '#' + id);
  E.chain = (id) => {
    const out = [];
    let s = byId.get(+id);
    while (s) { out.unshift(s); s = s.parent_id ? byId.get(s.parent_id) : null; }
    return out;
  };
  E.root = (id) => E.chain(id)[0];
  E.children = (id) => WP.SKILLS.filter((s) => s.parent_id === +id);
  E.goalTemplate = (id) => WP.GOALS.find((g) => g.id === id);
  E.level = (u, id) => (u.skills[id] ? u.skills[id].level : 0);
  E.findSkillByText = (text) => {
    const t = ' ' + text.toLowerCase() + ' ';
    const esc = (x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    return [...byId.values()].filter((s) => new RegExp('[^a-z0-9+#]' + esc(s.name.toLowerCase()) + '[^a-z0-9+#]').test(t))
      .sort((a, b) => b.name.length - a.name.length)[0] || null;
  };
  E.searchSkills = (q, exclude = new Set(), limit = 8) => {
    q = q.trim().toLowerCase();
    return [...byId.values()].filter((s) => !exclude.has(s.id) && (!q || s.name.toLowerCase().includes(q)))
      .sort((a, b) => (a.name.toLowerCase().startsWith(q) ? 0 : 1) - (b.name.toLowerCase().startsWith(q) ? 0 : 1) || a.name.localeCompare(b.name))
      .slice(0, limit);
  };

  /* ───────── effort model ───────── */
  const BASE_HOURS = [0, 2, 4, 6, 9, 12];
  const HEAVY = new Set([88, 71, 1574, 152, 1319, 385, 17, 177, 179, 612]);
  const LIGHT = new Set([256, 233, 74, 225, 21, 23]);
  const CATS = {
    infra: [177, 13, 17, 204, 1183, 1285],
    data: [92, 505, 19, 315, 179, 173, 167],
    ai: [1336, 559, 1319, 612, 385, 1628, 1226],
    process: [60, 231, 232],
    test: [386, 452, 378, 150],
    design: [78, 22, 21]
  };
  const catOf = (id) => {
    const chain = E.chain(id).reverse();
    for (const s of chain) for (const [c, ids] of Object.entries(CATS)) if (ids.includes(s.id)) return c;
    return 'default';
  };
  const STEP_TEXT = {
    1: ['Get oriented', 'read', 'Skim the docs map, set up a sandbox and name the 5 core concepts in your own words.'],
    2: ['Fundamentals', 'watch', 'Follow a structured tutorial end to end and keep a cheat sheet of what surprised you.'],
    3: ['Apply it to a real task', 'build', 'Implement a small feature in a real codebase and get it reviewed.'],
    4: ['Production-grade', 'build', 'Add tests, observability and error handling; cover the failure cases.'],
    5: ['Lead with it', 'review', 'Write a short design doc or teach a session; review other people’s work here.']
  };
  const CAT_TEXT = {
    infra: { 3: 'Provision or deploy a small service end to end, tear it down and redo it from code.', 4: 'Harden it: secrets, rollbacks, monitoring and a runbook for when it breaks.' },
    data: { 3: 'Answer three real questions from a messy dataset and explain your trade-offs.', 4: 'Make it repeatable: tests on the data, performance tuning and documented assumptions.' },
    ai: { 3: 'Build a tiny prototype and evaluate it on 10 test cases — note where it fails.', 4: 'Add evals, guardrails and a graceful fallback for when the model call fails.' },
    process: { 3: 'Run it with your team for one real cycle and collect feedback.', 4: 'Adapt it to your team’s context and coach someone else through it.' },
    test: { 3: 'Cover one real feature with automated checks and run them in CI.', 4: 'Stabilise flaky checks, add reporting and agree a quality bar with the team.' },
    design: { 3: 'Rebuild one real screen from a reference, matching spacing and every state.', 4: 'Make it systematic: tokens, accessibility pass and responsive behaviour.' }
  };

  const CUSTOM_STEP = {
    1: ['Get oriented', 'read', 'Learn the vocabulary and watch an expert do it from start to finish.'],
    2: ['Fundamentals', 'watch', 'Practise the basic technique little and often; keep notes on what goes wrong.'],
    3: ['Apply it for real', 'build', 'Use it in a real situation and ask someone experienced for honest feedback.'],
    4: ['Consistent quality', 'build', 'Repeat it under time pressure and to a standard; fix your recurring mistakes.'],
    5: ['Teach or lead', 'review', 'Coach a beginner or run it for a group — teaching exposes the gaps.']
  };
  function makeStep(skillId, level) {
    const [label, type, desc0] = (E.isCustom(skillId) ? CUSTOM_STEP : STEP_TEXT)[level];
    const cat = E.isCustom(skillId) ? 'custom' : catOf(skillId);
    const desc = (CAT_TEXT[cat] && CAT_TEXT[cat][level]) || desc0;
    const mult = HEAVY.has(+skillId) ? 1.4 : LIGHT.has(+skillId) ? 0.7 : 1;
    return {
      id: skillId + ':' + level, skillId: +skillId, level,
      skillName: E.name(skillId), label, type, desc,
      hours: Math.max(1, Math.round(BASE_HOURS[level] * mult)),
      phase: level <= 2 ? 1 : level === 3 ? 2 : 3
    };
  }
  E.PHASES = {
    1: { name: 'Orient & learn the fundamentals', hint: 'Levels 1–2 · build the mental model' },
    2: { name: 'Apply on real work', hint: 'Level 3 · learn by shipping something small' },
    3: { name: 'Go production-grade', hint: 'Levels 4–5 · reliability, depth and leading others' },
    4: { name: 'Capstone', hint: 'Prove it end to end' }
  };

  /* ───────── gap analysis ───────── */
  E.gaps = (u) => {
    if (!u.goal) return [];
    return Object.entries(u.goal.targets).map(([sid, need]) => {
      const id = +sid, have = E.level(u, id);
      const status = have >= need ? 'met' : have > 0 ? 'upgrade' : 'missing';
      return { id, name: E.name(id), have, need, delta: Math.max(0, need - have), status, chain: E.chain(id) };
    }).sort((a, b) => b.delta - a.delta || a.name.localeCompare(b.name));
  };
  E.fit = (u, targets) => {
    const ents = Object.entries(targets);
    const need = ents.reduce((a, [, n]) => a + n, 0) || 1;
    const have = ents.reduce((a, [id, n]) => a + Math.min(E.level(u, +id), n), 0);
    return Math.round((have / need) * 100);
  };
  E.estimateHours = (u, targets) => {
    let h = 0;
    for (const [id, need] of Object.entries(targets)) for (let l = E.level(u, +id) + 1; l <= need; l++) h += makeStep(id, l).hours;
    return h;
  };

  /* ───────── learning path ───────── */
  E.plan = (u) => {
    const g = u.goal;
    if (!g) return null;
    const steps = [];
    for (const [sid, need] of Object.entries(g.targets)) {
      const base = g.baseline[sid] != null ? g.baseline[sid] : E.level(u, +sid);
      for (let l = base + 1; l <= need; l++) steps.push(makeStep(sid, l));
    }
    const depth = (id) => E.chain(id).length;
    steps.sort((a, b) => a.phase - b.phase || depth(a.skillId) - depth(b.skillId) ||
      (g.targets[b.skillId] - g.targets[a.skillId]) || a.skillName.localeCompare(b.skillName) || a.level - b.level);
    const tpl = E.goalTemplate(g.templateId);
    steps.push({
      id: 'cap', skillId: null, level: 0, skillName: 'Capstone', label: 'Capstone', type: 'build', phase: 4, hours: 12,
      desc: g.capstone || (tpl && tpl.capstone) || 'Combine what you learned into one working deliverable and demo it.'
    });
    let next = null;
    for (const s of steps) {
      s.done = !!u.done[s.id];
      s.doneAt = s.done ? u.done[s.id].at : null;
      s.known = !s.done && s.skillId != null && E.level(u, s.skillId) >= s.level;
      s.todo = !s.done && !s.known;
      if (s.todo && !next) { next = s; s.next = true; }
    }
    const todo = steps.filter((s) => s.todo), done = steps.filter((s) => s.done);
    const remaining = todo.reduce((a, s) => a + s.hours, 0);
    const doneH = done.reduce((a, s) => a + s.hours, 0);
    const pace = Math.max(1, g.pace || 6);
    const weeks = Math.ceil(remaining / pace);
    return {
      steps, next, todo, done, remaining, doneHours: doneH, totalHours: remaining + doneH,
      pct: remaining + doneH ? Math.round((doneH / (remaining + doneH)) * 100) : 100,
      pace, weeks, eta: new Date(Date.now() + weeks * 7 * DAY)
    };
  };

  /* ───────── mutations with diff tracking ───────── */
  E.diff = (a, b) => {
    const ia = new Map(a.todo.map((s) => [s.id, s])), ib = new Map(b.todo.map((s) => [s.id, s]));
    const added = b.todo.filter((s) => !ia.has(s.id));
    const removed = a.todo.filter((s) => !ib.has(s.id));
    return {
      added, removed,
      hoursDelta: b.remaining - a.remaining,
      weeksDelta: b.weeks - a.weeks,
      keptDone: b.done.length,
      retiredDone: a.done.filter((s) => !b.steps.find((x) => x.id === s.id)).length
    };
  };
  E.describeDiff = (d) => {
    const p = [];
    if (d.added.length) p.push('+' + d.added.length + ' step' + (d.added.length > 1 ? 's' : ''));
    if (d.removed.length) p.push('−' + d.removed.length + ' step' + (d.removed.length > 1 ? 's' : ''));
    if (d.hoursDelta || !p.length) p.push((d.hoursDelta >= 0 ? '+' : '−') + Math.abs(d.hoursDelta) + ' h');
    if (d.weeksDelta) p.push('ETA ' + (d.weeksDelta > 0 ? '+' : '−') + Math.abs(d.weeksDelta) + ' wk');
    return p.join(' · ');
  };
  E.mutate = (u, label, fn) => {
    const before = u.goal ? E.plan(u) : null;
    fn(u);
    const after = u.goal ? E.plan(u) : null;
    if (!before || !after) return null;
    const d = E.diff(before, after);
    u.changes = u.changes || [];
    u.changes.unshift({ at: Date.now(), label, summary: E.describeDiff(d), added: d.added.map((s) => s.skillName + ' L' + s.level), removed: d.removed.map((s) => s.skillName + ' L' + s.level) });
    u.changes = u.changes.slice(0, 12);
    return d;
  };
  E.preview = (u, fn) => {
    const clone = JSON.parse(JSON.stringify(u));
    const before = E.plan(clone);
    fn(clone);
    return E.diff(before, E.plan(clone));
  };

  E.applyGoal = (u, g) => {
    const targets = g.targets || g.skills;
    const baseline = {};
    for (const id of Object.keys(targets)) baseline[id] = E.level(u, +id);
    u.goal = {
      kind: g.kind, templateId: g.templateId || null, title: g.title, direction: g.direction || 'custom',
      track: g.track || null, fromRole: u.roleId, targets: { ...targets }, baseline, pace: g.pace || 6, createdAt: Date.now(), capstone: g.capstone || null, content: g.content || null
    };
    u.changes = [{ at: Date.now(), label: 'Goal set: ' + g.title, summary: E.describeDiff(E.diff({ todo: [], remaining: 0, weeks: 0, done: [] }, E.plan(u))), added: [], removed: [] }];
  };
  E.setTarget = (u, id, level) => E.mutate(u, 'Target ' + E.name(id) + ' → L' + level, () => {
    if (u.goal.targets[id] == null) u.goal.baseline[id] = E.level(u, id);
    u.goal.targets[id] = Math.max(1, Math.min(5, level));
  });
  E.addTarget = (u, id, level = 3) => E.mutate(u, 'Added ' + E.name(id), () => {
    u.goal.baseline[id] = E.level(u, id);
    u.goal.targets[id] = level;
  });
  E.removeTarget = (u, id) => E.mutate(u, 'Removed ' + E.name(id), () => { delete u.goal.targets[id]; delete u.goal.baseline[id]; });
  E.setPace = (u, h) => E.mutate(u, 'Pace → ' + h + ' h/week', () => { u.goal.pace = h; });
  E.resetTargets = (u) => E.mutate(u, 'Reset to template', () => {
    const t = E.goalTemplate(u.goal.templateId);
    if (!t) return;
    u.goal.targets = { ...t.skills };
    u.goal.baseline = {};
    for (const id of Object.keys(t.skills)) u.goal.baseline[id] = E.level(u, +id);
  });

  /* ───────── profile ───────── */
  E.setSkill = (u, id, patch) => {
    const cur = u.skills[id] || { level: 0, years: 0 };
    const next = { ...cur, ...patch };
    if (next.level <= 0) { delete u.skills[id]; return; }
    u.skills[id] = next;
  };
  E.setSkillLevel = (u, id, level) => (u.goal ? E.mutate(u, E.name(id) + ' set to L' + level + ' in profile', () => E.setSkill(u, id, { level })) : E.setSkill(u, id, { level }));
  E.removeSkill = (u, id) => (u.goal ? E.mutate(u, E.name(id) + ' removed from profile', () => E.setSkill(u, id, { level: 0 })) : E.setSkill(u, id, { level: 0 }));
  E.addSkill = (u, id, level = 1) => E.setSkill(u, id, { level, years: 0 });

  /* ───────── progress ───────── */
  E.toggleStep = (u, stepId, at = Date.now()) => {
    const plan = E.plan(u);
    const step = plan.steps.find((s) => s.id === stepId);
    if (!step) return null;
    if (step.done) {
      delete u.done[stepId];
      if (step.skillId != null && E.level(u, step.skillId) >= step.level) {
        const base = u.goal.baseline[step.skillId] || 0;
        E.setSkill(u, step.skillId, { level: Math.max(base, step.level - 1) });
      }
      return { undone: step };
    }
    u.done[stepId] = { at, hours: step.hours, label: step.skillName + ' — ' + step.label };
    let levelUp = null;
    if (step.skillId != null && E.level(u, step.skillId) < step.level) {
      E.setSkill(u, step.skillId, { level: step.level });
      levelUp = { skill: step.skillName, level: step.level };
    }
    const after = E.plan(u);
    return { done: step, levelUp, next: after.next, finished: !after.next };
  };
  E.weeklyHours = (u, weeks = 6) => {
    const out = Array(weeks).fill(0);
    for (const d of Object.values(u.done)) {
      const w = Math.floor((Date.now() - d.at) / (7 * DAY));
      if (w >= 0 && w < weeks) out[weeks - 1 - w] += d.hours;
    }
    return out;
  };

  /* ───────── users ───────── */
  E.newUser = ({ name, roleId, years, seedSkills }) => {
    const u = { id: 'u' + Math.random().toString(36).slice(2, 8), name, roleId: roleId || null, years: +years || 0, skills: {}, goal: null, done: {}, changes: [] };
    const tpl = roleId && E.goalTemplate(roleId);
    if (seedSkills && tpl) for (const [id, lv] of Object.entries(tpl.skills)) E.setSkill(u, +id, { level: lv, years: Math.max(1, Math.round(u.years / 2)) });
    return u;
  };
  E.stats = (u) => {
    const p = u.goal ? E.plan(u) : null;
    return { plan: p, pct: p ? p.pct : 0, skillCount: Object.keys(u.skills).length };
  };

  /* ───────── recommendations ───────── */
  E.recommend = (u, filterSkill = null) => {
    if (u.goal && u.goal.content) {   // custom goal: content was supplied by the agent
      const c = u.goal.content, fill = WP.MOVIES.filter((m) => m.tags.length === 1 && m.tags[0] === 'all');   // only theme-neutral films (practice / mastery)
      return { movies: [...(c.movies || []), ...fill].slice(0, 6).map((m) => ({ ...m, matched: [] })), videos: (c.videos || []).map((v) => ({ ...v, matched: [] })), articles: (c.articles || []).map((a) => ({ ...a, matched: [] })) };
    }
    const gaps = u.goal ? E.gaps(u) : [];
    const gapIds = new Map(gaps.filter((g) => g.delta > 0).map((g) => [g.id, g]));
    const targetIds = new Set(u.goal ? Object.keys(u.goal.targets).map(Number) : []);
    const track = u.goal && u.goal.track;
    const score = (item) => {
      let s = 0; const why = [];
      for (const id of item.skills || []) {
        if (filterSkill && id !== filterSkill) continue;
        if (gapIds.has(id)) { s += 3 + gapIds.get(id).delta * 0.3; why.push(E.name(id)); }
        else if (targetIds.has(id)) { s += 1; why.push(E.name(id)); }
      }
      if (filterSkill && !(item.skills || []).includes(filterSkill)) return { s: -1, why: [] };
      if (track && item.tags.includes(track)) { s += 2; if (!why.length) why.push(WP.TRACKS[track].label + ' track'); }
      if (item.tags.includes('all')) s += 0.5;
      return { s, why };
    };
    const rank = (arr, n) => arr.map((i) => ({ ...i, ...(() => { const r = score(i); return { score: r.s, matched: r.why }; })() }))
      .filter((i) => (filterSkill ? i.score >= 0 && (i.skills || []).includes(filterSkill) : true))
      .sort((a, b) => b.score - a.score).slice(0, n);
    return { movies: filterSkill ? [] : rank(WP.MOVIES, 6), videos: rank(WP.VIDEOS, 6), articles: rank(WP.ARTICLES, 6) };
  };
})();
