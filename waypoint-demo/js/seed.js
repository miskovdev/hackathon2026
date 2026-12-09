/* Demo data: three fictional teammates, each with a different kind of career move.
   Progress is seeded by really completing steps through the engine, so every number on screen is consistent. */
(function () {
  const WP = (window.WP = window.WP || {});
  const E = WP.engine;
  const DAY = 86400000;
  const sk = (u, list) => list.forEach(([id, level, years]) => E.setSkill(u, id, { level, years }));
  const complete = (u, list) => list.forEach(([id, daysAgo]) => E.toggleStep(u, id, Date.now() - daysAgo * DAY));

  function maya() {
    const u = E.newUser({ name: 'Maya Kovalenko', roleId: 'frontend-eng', years: 6 });
    u.id = 'u-maya';
    sk(u, [[7, 4, 6], [26, 4, 4], [9, 4, 5], [33, 3, 3], [21, 4, 6], [22, 4, 6], [233, 4, 6], [377, 3, 4], [13, 2, 1], [75, 2, 1], [256, 4, 5], [14, 2, 1], [92, 2, 2], [452, 3, 3]]);
    E.applyGoal(u, { ...WP.GOALS.find((g) => g.id === 'ai-eng'), templateId: 'ai-eng', direction: 'horizontal', pace: 8 });
    complete(u, [['559:1', 38], ['559:2', 33], ['75:3', 29], ['558:1', 24], ['559:3', 19], ['558:2', 12], ['13:3', 8], ['1574:1', 3]]);
    u.changes = [
      { at: Date.now() - 10 * DAY, label: 'Added Claude Code', summary: '+3 steps · +12 h · ETA +2 wk', added: ['Claude Code L1', 'Claude Code L2', 'Claude Code L3'], removed: [] },
      { at: Date.now() - 40 * DAY, label: 'Goal set: AI Engineer', summary: 'Path created', added: [], removed: [] }
    ];
    return u;
  }
  function daniel() {
    const u = E.newUser({ name: 'Daniel Okafor', roleId: 'qa-auto', years: 3 });
    u.id = 'u-daniel';
    sk(u, [[386, 4, 3], [414, 3, 3], [150, 4, 3], [74, 3, 2], [378, 2, 1], [377, 3, 2], [225, 4, 3], [233, 3, 2], [7, 2, 1], [231, 3, 2]]);
    E.applyGoal(u, { ...WP.GOALS.find((g) => g.id === 'sdet'), templateId: 'sdet', direction: 'vertical', pace: 6 });
    complete(u, [['521:1', 21], ['521:2', 16], ['7:3', 9], ['74:4', 4]]);
    return u;
  }
  function sofia() {
    const u = E.newUser({ name: 'Sofia Marchetti', roleId: 'backend-senior', years: 8 });
    u.id = 'u-sofia';
    sk(u, [[33, 4, 7], [14, 4, 6], [92, 4, 7], [13, 3, 4], [377, 4, 7], [233, 4, 8], [17, 2, 2], [19, 3, 3], [71, 2, 2], [225, 3, 4], [231, 3, 4], [232, 2, 2], [60, 1, 1]]);
    E.applyGoal(u, { ...WP.GOALS.find((g) => g.id === 'tech-lead'), templateId: 'tech-lead', direction: 'vertical', pace: 4 });
    complete(u, [['60:2', 14], ['17:3', 6]]);
    return u;
  }

  WP.seed = {
    VERSION: 3,
    create() {
      return { version: WP.seed.VERSION, currentUserId: 'u-maya', theme: null, users: [maya(), daniel(), sofia()] };
    }
  };

  /* ───────── persistence (best-effort; the page works without storage) ───────── */
  const KEY = 'waypoint.demo';
  WP.store = {
    state: null,
    load() {
      try {
        const raw = localStorage.getItem(KEY);
        if (raw) { const s = JSON.parse(raw); if (s.version === WP.seed.VERSION) this.state = s; }
      } catch (e) { /* storage unavailable */ }
      if (!this.state) this.state = WP.seed.create();
      return this.state;
    },
    save() { try { this.state.customSkills = WP.customSkills; localStorage.setItem(KEY, JSON.stringify(this.state)); } catch (e) { /* ignore */ } },
    reset() { try { localStorage.removeItem(KEY); } catch (e) { /* ignore */ } this.state = WP.seed.create(); },
    user() { return this.state.users.find((u) => u.id === this.state.currentUserId) || this.state.users[0]; }
  };
})();
