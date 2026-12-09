/* Agent layer.
   - callModel(): where a real LLM plugs in. Set WP.config.endpoint to a URL that accepts
     POST {task, payload, context} and returns JSON. With no endpoint a built-in SIMULATED model answers
     (so the demo works offline and never needs a key).
   - run(): timeout → one retry → deterministic rule-based fallback. The UI always tells the user which one answered.
   - “Simulate outage” makes the model call fail on purpose so the fallback can be shown on camera. */
(function () {
  const WP = (window.WP = window.WP || {});
  const E = WP.engine;
  const cfg = (WP.config = Object.assign({ endpoint: null, timeoutMs: 8000, simulateOutage: false }, WP.config));
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const list = (a) => (a.length <= 1 ? a.join('') : a.slice(0, -1).join(', ') + ' and ' + a[a.length - 1]);

  /* ───────── shared helpers ───────── */
  function scoreGoals(text, u) {
    const t = ' ' + text.toLowerCase().replace(/[^a-z0-9+#. ]/g, ' ') + ' ';
    return WP.GOALS.map((g) => {
      let s = 0; const hits = [];
      for (const k of g.kw) if (k.length <= 2 ? t.includes(' ' + k + ' ') : new RegExp('\\b' + k.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).test(t)) { s += k.includes(' ') ? 3 : 2; hits.push(k); }
      if (t.includes(g.title.toLowerCase())) s += 4;
      for (const id of Object.keys(g.skills)) if (t.includes(E.name(id).toLowerCase()) && E.name(id).length > 3) { s += 1.5; hits.push(E.name(id)); }
      if (/\b(senior|lead|manage|principal|staff)\b/.test(t) && g.rank >= 3) s += 0.5;
      return { goal: g, score: s, hits: [...new Set(hits)] };
    }).filter((x) => x.score > 0).sort((a, b) => b.score - a.score);
  }
  /* ───────── off-tech careers (“I want to become a cook”) ─────────
     The simulated model carries a few curated blueprints; anything else gets a generic starter plan.
     A real LLM would draft these skills and resources itself. */
  const YT = (title, channel, type) => ({ title, channel, type });
  const BLUEPRINTS = [
    { kw: ['cook', 'chef', 'kitchen', 'culinary', 'baker', 'baking', 'pastry'], title: 'Professional Cook',
      capstone: 'Cook a three-course dinner for six guests, on time — then write down what you would change.',
      skills: [['Knife skills', 4, 'Speed and safety come before everything else in a kitchen.'], ['Cooking methods (sauté, roast, braise)', 4, 'The handful of techniques behind most dishes.'], ['Food safety & hygiene', 4, 'Non-negotiable — and usually required for hiring.'], ['Mise en place & workflow', 3, 'How cooks stay calm during service.'], ['Seasoning & flavour balance', 4, 'What separates edible from memorable.'], ['Stocks, sauces & soups', 3, 'The foundation of classical cooking.'], ['Baking basics', 2, 'Enough to cover bread and simple pastry.'], ['Menu planning & costing', 3, 'Needed to move from cook to sous-chef.'], ['Working a busy service', 3, 'Teamwork under pressure — practise in a real kitchen.']],
      content: {
        movies: [{ title: 'Ratatouille', year: 2007, kind: 'Film', why: 'A feel-good look at technique, taste and earning your place in a kitchen.' }, { title: 'Chef', year: 2014, kind: 'Film', why: 'Rebuilding a career by going back to simple, honest cooking.' }, { title: 'The Bear', year: 2022, kind: 'Series', why: 'The unglamorous reality of kitchen workflow, pressure and teamwork.' }, { title: 'Chef’s Table', year: 2015, kind: 'Series', why: 'Profiles of chefs on craft and creativity.' }, { title: 'Burnt', year: 2015, kind: 'Film', why: 'A cautionary tale about perfectionism and leading a brigade.' }],
        videos: [{ ...YT('How to use a chef’s knife: essential knife skills', 'Jacques Pépin', 'Tutorial') }, { ...YT('The five French mother sauces explained', 'Bon Appétit', 'Explainer') }, { ...YT('Basic cooking techniques every beginner should learn', 'Joshua Weissman', 'Tutorial') }, { ...YT('How a restaurant kitchen runs during service', 'Kitchen documentary', 'Deep dive') }],
        articles: [{ title: 'ServSafe — food safety training & certification', source: 'servsafe.com', url: 'https://www.servsafe.com/', why: 'The standard food-handler credential in many kitchens.' }, { title: 'The Culinary Institute of America', source: 'ciachef.edu', url: 'https://www.ciachef.edu/', why: 'See what a professional curriculum covers, then borrow it.' }, { title: 'Serious Eats', source: 'seriouseats.com', url: 'https://www.seriouseats.com/', why: 'Technique-first recipes that explain the “why”.' }, { title: 'FoodSafety.gov', source: 'foodsafety.gov', url: 'https://www.foodsafety.gov/', why: 'Safe temperatures and storage basics.' }] } },
    { kw: ['photographer', 'photography', 'photograph', 'camera'], title: 'Photographer',
      capstone: 'Shoot, edit and present a 15-image series on one theme.',
      skills: [['Exposure (aperture, shutter, ISO)', 4, 'The core of every shot.'], ['Composition & framing', 4, 'What makes a photo read.'], ['Lighting (natural & flash)', 3, 'Light is the real subject.'], ['Camera & lens handling', 3, 'Fast, instinctive control.'], ['Photo editing workflow', 3, 'Consistent, efficient post-processing.'], ['Directing people', 3, 'Relaxing subjects and getting natural results.'], ['Building a portfolio', 3, 'Your CV in this field.'], ['Clients & pricing', 2, 'Needed to turn it into paid work.']],
      content: { movies: [{ title: 'Finding Vivian Maier', year: 2013, kind: 'Documentary', why: 'A street photographer discovered after her death.' }, { title: 'Rear Window', year: 1954, kind: 'Film', why: 'A masterclass in framing and visual storytelling.' }, { title: 'Blow-Up', year: 1966, kind: 'Film', why: 'On looking closely and what a photograph reveals.' }],
        videos: [YT('Exposure triangle explained', 'Peter McKinnon', 'Explainer'), YT('Composition rules for beginners', 'Tony & Chelsea Northrup', 'Tutorial'), YT('Natural light portrait photography', 'Photography tutorial', 'Tutorial')],
        articles: [{ title: 'Photography Life', source: 'photographylife.com', url: 'https://photographylife.com/', why: 'Clear beginner and gear guides.' }, { title: 'Cambridge in Colour tutorials', source: 'cambridgeincolour.com', url: 'https://www.cambridgeincolour.com/tutorials.htm', why: 'Technical fundamentals explained well.' }, { title: 'Magnum Photos', source: 'magnumphotos.com', url: 'https://www.magnumphotos.com/', why: 'Study great work to train your eye.' }] } },
    { kw: ['teacher', 'teach', 'tutor', 'educator', 'lecturer'], title: 'Teacher',
      capstone: 'Plan and teach a 45-minute lesson, collect feedback and revise it.',
      skills: [['Lesson planning', 4, 'Clear aims, sequencing and timing.'], ['Classroom management', 4, 'The biggest worry for new teachers.'], ['Explaining clearly', 4, 'Examples, analogies and checking understanding.'], ['Assessment & feedback', 3, 'Knowing what students actually learned.'], ['Differentiating for learners', 3, 'Reaching the whole room.'], ['Working with parents & colleagues', 2, 'Part of the job beyond the lesson.']],
      content: { movies: [{ title: 'Dead Poets Society', year: 1989, kind: 'Film', why: 'Inspiration and its risks.' }, { title: 'Stand and Deliver', year: 1988, kind: 'Film', why: 'High expectations as a teaching method.' }, { title: 'Abbott Elementary', year: 2021, kind: 'Series', why: 'Comedy built on very real school life.' }],
        videos: [YT('Classroom management strategies for new teachers', 'Edutopia', 'Tutorial'), YT('How to plan a great lesson', 'Teaching tutorial', 'Tutorial'), YT('Questioning techniques that check understanding', 'Edutopia', 'Explainer')],
        articles: [{ title: 'Edutopia', source: 'edutopia.org', url: 'https://www.edutopia.org/', why: 'Practical, research-based classroom ideas.' }, { title: 'Khan Academy', source: 'khanacademy.org', url: 'https://www.khanacademy.org/', why: 'Study how clear explanations are structured.' }] } },
    { kw: ['writer', 'author', 'novelist', 'journalist', 'novel', 'copywriter'], title: 'Writer',
      capstone: 'Write and polish a 2,000-word piece and submit it somewhere.',
      skills: [['Clear sentences & editing', 4, 'Rewriting is most of writing.'], ['Story structure', 4, 'How readers stay with you.'], ['Daily writing habit', 3, 'Consistency beats inspiration.'], ['Research & interviewing', 3, 'Makes writing credible.'], ['Voice & style', 3, 'What makes your work yours.'], ['Pitching & publishing', 2, 'Getting read.']],
      content: { movies: [{ title: 'Finding Forrester', year: 2000, kind: 'Film', why: 'A mentor relationship built on writing.' }, { title: 'Wonder Boys', year: 2000, kind: 'Film', why: 'The anxiety of the unfinished book.' }, { title: 'Adaptation', year: 2002, kind: 'Film', why: 'Writer’s block turned into the story.' }],
        videos: [YT('Creative writing lectures', 'Brandon Sanderson', 'Course'), YT('How to outline a story', 'Writing tutorial', 'Tutorial'), YT('Self-editing for beginners', 'Reedsy', 'Tutorial')],
        articles: [{ title: 'Reedsy blog', source: 'reedsy.com', url: 'https://reedsy.com/blog/', why: 'Craft and publishing guides.' }, { title: 'Purdue OWL', source: 'owl.purdue.edu', url: 'https://owl.purdue.edu/', why: 'Reference for grammar and style.' }, { title: 'Poynter', source: 'poynter.org', url: 'https://www.poynter.org/', why: 'Journalism craft and ethics.' }] } }
  ];
  const cap = (s) => s.charAt(0).toUpperCase() + s.slice(1);
  function occupation(text) {
    const m = text.match(/\b(?:become|be|work as|working as|career as|train as)\s+(?:an?|the)?\s*([a-z][a-z' \-]{2,40}?)(?:\s+(?:who|that|and|with|using|in|at|for|so)\b|[.,!?]|$)/i);
    return (m ? m[1] : text).trim().replace(/\s+/g, ' ').slice(0, 40);
  }
  function matchBlueprint(text) {
    const t = text.toLowerCase();
    return BLUEPRINTS.map((b) => ({ b, score: b.kw.filter((k) => new RegExp('\\b' + k).test(t)).length * 2 })).filter((x) => x.score).sort((a, b) => b.score - a.score)[0] || null;
  }
  function customResult(text, bp, offline) {
    if (bp && !offline) {
      const n = bp.skills.length;
      return { direction: 'custom', confidence: 0.86, alternatives: [], extras: [],
        custom: { title: bp.title, generic: false, capstone: bp.capstone, content: bp.content, skills: bp.skills.map(([name, level, why]) => ({ name, level, why })) },
        reasons: ['**' + bp.title + '** is outside tech, so this is a full career change rather than a stack switch.', 'I drafted ' + n + ' skills in the order a beginner usually needs them — edit, add or remove any in the next step.', 'What carries over from your current career: structured learning, deliberate practice and tracking progress. The path and coach work the same way.'] };
    }
    const X = occupation(text), title = cap(X);
    const g = [['core concepts', 3, 'The vocabulary and ideas everything else builds on.'], ['essential techniques', 4, 'The hands-on core of the work.'], ['tools & equipment', 3, 'Using the standard tools confidently.'], ['standards & safety', 3, 'What professionals are expected to get right.'], ['real-world practice', 4, 'Doing it for real, with feedback.'], ['mentors & community', 2, 'Finding people who are already doing it.']];
    const q = encodeURIComponent(X);
    return { direction: 'custom', confidence: offline ? 0.3 : 0.55, alternatives: [], extras: [],
      custom: { title, generic: true, capstone: 'Complete one small real-world project as a ' + X + ' and ask an experienced person for feedback.', skills: g.map(([n, level, why]) => ({ name: title + ': ' + n, level, why })),
        content: { movies: [], videos: [{ title: X + ' for beginners', channel: 'YouTube', type: 'Tutorial' }, { title: 'A day in the life of a ' + X, channel: 'YouTube', type: 'Documentary' }, { title: 'How to become a ' + X, channel: 'YouTube', type: 'Explainer' }],
          articles: [{ title: 'How to become a ' + X, source: 'google.com', url: 'https://www.google.com/search?q=' + encodeURIComponent('how to become a ' + X), why: 'Search results to find training routes and requirements.' }, { title: 'Occupational Outlook Handbook', source: 'bls.gov', url: 'https://www.bls.gov/ooh/', why: 'Duties, pay and outlook for many careers (US data).' }] } },
      reasons: [(offline ? 'The agent is unavailable, so I can only offer a **generic starter plan** for “' + title + '”.' : 'I don’t have a curated plan for **' + title + '**, so I drafted a generic starter plan.'), 'Rename or replace the skills in the next step with ones specific to this career.'] };
  }
  const goalReply = (r) => {
    if (r.custom) { WP.agent.lastCustom = r.custom; return { text: r.reasons.join(' ') + ' Starting skills: ' + list(r.custom.skills.slice(0, 5).map((s) => s.name)) + '…', actions: [{ label: 'Use “' + r.custom.title + '”', type: 'useCustom', value: 'x' }] }; }
    if (r.goalId) return { text: r.reasons.join(' '), actions: [{ label: 'Use ' + E.goalTemplate(r.goalId).title, type: 'useGoal', value: r.goalId }] };
    return { text: r.reasons[0], actions: [] };
  };
  const BECOME = /(become|want to be\b|who do i want|career change|change careers)/;

  function directionFor(u, goal) {
    const cur = u.roleId && E.goalTemplate(u.roleId);
    if (goal.kind === 'stack') return 'newstack';
    if (goal.kind === 'project') return 'project';
    if (!cur) return 'horizontal';
    return goal.track === cur.track || goal.ladder === 'management' ? 'vertical' : 'horizontal';
  }
  const nextLine = (u) => {
    const p = E.plan(u);
    if (!p || !p.next) return null;
    return p;
  };

  /* ───────── simulated LLM: richer, personalised answers ───────── */
  const simulated = {
    async 'interpret-goal'({ text, user }) {
      const ranked = scoreGoals(text, user), bp = matchBlueprint(text);
      if (!ranked.length || ranked[0].score < 2 || (bp && bp.score >= ranked[0].score)) return customResult(text, bp && bp.b, false);
      const top = ranked[0];
      const conf = Math.min(0.96, 0.45 + top.score / (top.score + (ranked[1] ? ranked[1].score : 1)) * 0.45 + Math.min(0.1, top.score / 40));
      const strengths = Object.entries(user.skills).filter(([id, s]) => s.level >= 3 && top.goal.skills[id]).map(([id]) => E.name(id));
      const gapsN = Object.entries(top.goal.skills).filter(([id, n]) => E.level(user, +id) < n);
      const reasons = [
        'Your wording points to **' + top.goal.title + '**' + (top.hits.length ? ' (signals: ' + top.hits.slice(0, 4).join(', ') + ')' : '') + '.',
        strengths.length ? 'You already carry over ' + list(strengths.slice(0, 4)) + ' — that is a real head start.' : 'You’d be starting mostly from scratch, so the path begins with fundamentals.',
        gapsN.length + ' skills need work; the biggest jump is ' + E.name(gapsN.sort((a, b) => (b[1] - E.level(user, +b[0])) - (a[1] - E.level(user, +a[0])))[0][0]) + '.'
      ];
      const extras = [];
      const t = text.toLowerCase();
      if (/(product|ship|startup|build)/.test(t) && !top.goal.skills[559]) extras.push({ id: 559, level: 3, why: 'You mention building products — prompt craft pays off quickly.' });
      if (/(reliab|production|uptime|incident|scal)/.test(t) && !top.goal.skills[134]) extras.push({ id: 134, level: 3, why: 'You mention reliability — observability is the first lever.' });
      if (/(lead|team|mentor)/.test(t) && !top.goal.skills[231]) extras.push({ id: 231, level: 3, why: 'You mention leading people — agile practice is the common language.' });
      return { goalId: top.goal.id, direction: directionFor(user, top.goal), confidence: conf, reasons, alternatives: ranked.slice(1, 3).map((r) => r.goal.id), extras };
    },
    async 'explain-skill'({ user, skillId }) {
      const g = user.goal, need = g.targets[skillId], have = E.level(user, skillId);
      const chain = E.chain(skillId).map((s) => s.name);
      const kids = E.children(skillId).filter((c) => g.targets[c.id]).map((c) => c.name);
      const plan = E.plan(user), first = plan.steps.find((s) => s.skillId === skillId && s.todo);
      let t = '**' + E.name(skillId) + '** is in your path because ' + g.title + ' expects **' + WP.LEVELS[need] + '** (L' + need + '); you’re at ' + WP.LEVELS[have] + ' (L' + have + '). ';
      if (chain.length > 1) t += 'It sits under ' + chain.slice(0, -1).join(' › ') + ', so that foundation carries over. ';
      if (kids.length) t += 'It also unlocks ' + list(kids) + ' later in your path. ';
      t += first ? 'Start with “' + first.label + '” (~' + first.hours + ' h).' : 'You already meet this one.';
      return { text: t };
    },
    async chat({ text, user }) {
      const t = text.toLowerCase();
      const plan = user.goal ? E.plan(user) : null;
      if (BECOME.test(t)) return goalReply(await simulated['interpret-goal']({ text, user }));
      if (!user.goal) return { text: 'You don’t have a goal yet. Tell me who you want to become and I’ll map it to skills.', actions: [{ label: 'Pick a goal', type: 'goto', value: 'goal' }] };
      if (/(next|what should i|continue|start)/.test(t)) {
        if (!plan.next) return { text: 'You’ve finished every step — time for the capstone demo and picking your next goal. 🎉', actions: [] };
        const n = plan.next;
        return { text: 'Do **' + n.skillName + ' — ' + n.label + '** next (~' + n.hours + ' h). ' + n.desc + ' It comes first because ' + (n.phase === 1 ? 'fundamentals unlock everything after them.' : n.phase === 2 ? 'you’ve earned the right to apply it on real work.' : 'the basics are done and this is what makes you production-ready.'),
          actions: [{ label: 'Open path', type: 'goto', value: 'path' }, { label: 'Mark as done', type: 'done', value: n.id }, { label: 'Find resources', type: 'discover', value: n.skillId }] };
      }
      if (/(progress|how am i|status|doing)/.test(t)) return { text: 'You’re **' + plan.pct + '%** through the path to ' + user.goal.title + ': ' + plan.done.length + ' steps done, ' + plan.todo.length + ' to go (~' + plan.remaining + ' h, about ' + plan.weeks + ' weeks at ' + plan.pace + ' h/week).', actions: [{ label: 'See progress', type: 'goto', value: 'progress' }] };
      const hrs = t.match(/(\d{1,2})\s*(h|hr|hrs|hours)/);
      if (hrs || /(faster|speed|quicker|slower|pace)/.test(t)) {
        const h = hrs ? Math.min(30, Math.max(1, +hrs[1])) : plan.pace + 4;
        const d = E.preview(user, (c) => { c.goal.pace = h; });
        return { text: 'At **' + h + ' h/week** you’d finish in ' + (plan.weeks + d.weeksDelta) + ' weeks instead of ' + plan.weeks + ' (' + (d.weeksDelta <= 0 ? '' : '+') + d.weeksDelta + ' wk). Want me to apply it?', actions: [{ label: 'Set ' + h + ' h/week', type: 'pace', value: h }] };
      }
      const skill = E.findSkillByText(t);
      if (skill && /(remove|drop|skip|don.?t need)/.test(t) && user.goal.targets[skill.id]) {
        const d = E.preview(user, (c) => { delete c.goal.targets[skill.id]; });
        return { text: 'Dropping **' + skill.name + '** removes ' + d.removed.length + ' steps (' + Math.abs(d.hoursDelta) + ' h). Heads-up: ' + user.goal.title + ' normally expects it, so you may need it for interviews or on the job.', actions: [{ label: 'Remove ' + skill.name, type: 'remove', value: skill.id }] };
      }
      if (skill && /(add|include|learn|want)/.test(t) && !user.goal.targets[skill.id]) {
        const d = E.preview(user, (c) => { c.goal.baseline[skill.id] = E.level(c, skill.id); c.goal.targets[skill.id] = 3; });
        return { text: 'Adding **' + skill.name + '** at Working level adds ' + d.added.length + ' steps (+' + d.hoursDelta + ' h, +' + d.weeksDelta + ' wk).', actions: [{ label: 'Add ' + skill.name, type: 'add', value: skill.id }] };
      }
      if (skill && /(why|explain|what.*for)/.test(t) && user.goal.targets[skill.id]) return simulated['explain-skill']({ user, skillId: skill.id });
      return { text: 'I can tell you what to do next, check progress, explain why a skill is in your path, or re-plan (try “I only have 4 hours a week” or “drop Jenkins”).', actions: [] };
    }
  };

  /* ───────── rule-based fallback: deterministic, plain, always available ───────── */
  const rules = {
    'interpret-goal'({ text, user }) {
      const top = scoreGoals(text, user)[0];
      if (!top || top.score < 2) return customResult(text, null, true);
      return { goalId: top.goal.id, direction: directionFor(user, top.goal), confidence: 0.5, reasons: ['Keyword match: ' + top.hits.join(', ') + '.'], alternatives: [], extras: [] };
    },
    'explain-skill'({ user, skillId }) {
      const g = user.goal;
      return { text: E.name(skillId) + ': target L' + g.targets[skillId] + ', current L' + E.level(user, skillId) + '. Required by “' + g.title + '”.' };
    },
    chat({ text, user }) {
      const t = text.toLowerCase(), plan = user.goal && E.plan(user);
      if (BECOME.test(t)) return goalReply(rules['interpret-goal']({ text, user }));
      if (!plan) return { text: 'Offline mode: set a goal first.', actions: [{ label: 'Pick a goal', type: 'goto', value: 'goal' }] };
      if (/next|continue|start/.test(t) && plan.next) return { text: 'Next step: ' + plan.next.skillName + ' — ' + plan.next.label + ' (' + plan.next.hours + ' h).', actions: [{ label: 'Open path', type: 'goto', value: 'path' }] };
      if (/progress|status/.test(t)) return { text: plan.pct + '% done, ' + plan.remaining + ' h remaining.', actions: [] };
      const m = t.match(/(\d{1,2})\s*(h|hr|hrs|hours)/);
      if (m) return { text: 'Pace can be set to ' + m[1] + ' h/week.', actions: [{ label: 'Set ' + m[1] + ' h/week', type: 'pace', value: Math.min(30, +m[1]) }] };
      return { text: 'Offline mode: I can answer “what’s next”, “progress” and “N hours a week” until the agent is back.', actions: [] };
    }
  };

  /* ───────── model call + resilience ───────── */
  async function callModel(task, payload) {
    if (cfg.simulateOutage) { await sleep(500); throw new Error('Model unreachable (simulated outage)'); }
    if (cfg.endpoint) {
      const ctl = new AbortController();
      const timer = setTimeout(() => ctl.abort(), cfg.timeoutMs);
      try {
        const res = await fetch(cfg.endpoint, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ task, payload: { text: payload.text, skillId: payload.skillId }, context: summarise(payload.user) }), signal: ctl.signal });
        if (!res.ok) throw new Error('HTTP ' + res.status);
        return await res.json();
      } finally { clearTimeout(timer); }
    }
    await sleep(650 + Math.random() * 500);
    return simulated[task](payload);
  }
  function summarise(u) { return { role: u.roleId, goal: u.goal && u.goal.title, skills: Object.fromEntries(Object.entries(u.skills).map(([id, s]) => [E.name(id), s.level])) }; }

  WP.agent = {
    /** Returns {data, source:'model'|'fallback', error?}. Never throws. */
    async run(task, payload) {
      let lastErr;
      for (let attempt = 0; attempt < 2; attempt++) {
        try { return { data: await callModel(task, payload), source: 'model' }; }
        catch (e) { lastErr = e; if (attempt === 0) await sleep(250); }
      }
      return { data: rules[task](payload), source: 'fallback', error: String(lastErr && lastErr.message || lastErr) };
    },
    cfg
  };
})();
