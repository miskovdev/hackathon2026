/* Waypoint UI — views, wizard, coach drawer. Rendering is string templates + one delegated event handler. */
(function () {
  const WP = window.WP, E = WP.engine, S = WP.store, A = WP.agent;
  const state = S.load();
  E.loadCustom(state.customSkills);
  const $ = (s, r = document) => r.querySelector(s);
  const user = () => S.user();
  const save = () => S.save();

  const ui = {
    view: 'overview', menu: false, coachOpen: false, msgs: [], coachBusy: false,
    wiz: { mode: 'guided', step: 1, direction: null, targetId: null, draft: null, text: '', ai: null, loading: false, customName: '' },
    gapFilter: 'all', explain: {}, discSkill: null, mood: null, playlist: null,
    whatif: { action: 'remove', skillId: '', pace: '' }, dismissed: null
  };

  /* ───────── tiny helpers ───────── */
  const esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const md = (s) => esc(s).replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>');
  const ICONS = {
    home: '<path d="M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>',
    user: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
    target: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="5"/><circle cx="12" cy="12" r="1"/>',
    layers: '<path d="M12 3 3 8l9 5 9-5z"/><path d="m3 13 9 5 9-5"/>',
    route: '<circle cx="6" cy="19" r="2.5"/><circle cx="18" cy="5" r="2.5"/><path d="M8.5 19H16a3.5 3.5 0 0 0 0-7H8a3.5 3.5 0 0 1 0-7h7.5"/>',
    trend: '<path d="m3 17 6-6 4 4 8-8"/><path d="M15 7h6v6"/>',
    compass: '<circle cx="12" cy="12" r="9"/><path d="m15.5 8.5-2 5-5 2 2-5z"/>',
    users: '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20a6.5 6.5 0 0 1 13 0"/><circle cx="17.5" cy="9" r="2.5"/><path d="M17 14.5a5 5 0 0 1 4.5 5"/>',
    sparkles: '<path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"/><path d="M19 16l.8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8z"/>',
    plus: '<path d="M12 5v14M5 12h14"/>', x: '<path d="M6 6l12 12M18 6 6 18"/>', check: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
    chev: '<path d="m9 6 6 6-6 6"/>', play: '<path d="M7 4.5v15l13-7.5z"/>',
    music: '<path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>',
    film: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 4v16M17 4v16M3 9h4M3 15h4M17 9h4M17 15h4"/>',
    book: '<path d="M4 4.5A2.5 2.5 0 0 1 6.5 2H20v17H6.5A2.5 2.5 0 0 0 4 21.5z"/><path d="M4 21.5V4.5"/>',
    up: '<path d="M12 20V5M5 12l7-7 7 7"/>', right: '<path d="M4 12h16M13 5l7 7-7 7"/>',
    swap: '<path d="M4 8h14l-3-3M20 16H6l3 3"/>', refresh: '<path d="M20 11a8 8 0 0 0-14.5-4M4 4v4h4M4 13a8 8 0 0 0 14.5 4M20 20v-4h-4"/>',
    trash: '<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/>', edit: '<path d="M4 20h4L19 9l-4-4L4 16z"/>',
    search: '<circle cx="11" cy="11" r="6.5"/><path d="m16 16 5 5"/>', sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5 19 19M5 19l1.5-1.5M17.5 6.5 19 5"/>',
    moon: '<path d="M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z"/>', alert: '<path d="M12 3 2 20h20z"/><path d="M12 10v4M12 17v.5"/>',
    lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>', clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
    flag: '<path d="M5 21V4M5 4h11l-2 4 2 4H5"/>', ext: '<path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>',
    pin: '<path d="M12 21s7-6.2 7-11.5A7 7 0 0 0 5 9.5C5 14.8 12 21 12 21z"/><circle cx="12" cy="9.5" r="2.5"/>', info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8v.5"/>'
  };
  const ic = (n, cls = '') => `<svg class="ic ${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[n] || ''}</svg>`;
  const PALETTE = ['#3b34c9', '#ea580c', '#0891b2', '#c026d3', '#059669', '#db2777', '#ca8a04', '#475569'];
  const hash = (s) => [...String(s)].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7);
  const initials = (n) => n.split(/\s+/).map((w) => w[0]).slice(0, 2).join('').toUpperCase();
  const avatar = (u, lg) => `<span class="avatar ${lg ? 'lg' : ''}" style="background:${PALETTE[hash(u.id) % PALETTE.length]}" aria-hidden="true">${esc(initials(u.name))}</span>`;
  const fmtDate = (d) => new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' }).format(new Date(d));
  const ago = (t) => { const d = Math.round((Date.now() - t) / 864e5); return d <= 0 ? 'today' : d === 1 ? 'yesterday' : d < 14 ? d + ' d ago' : Math.round(d / 7) + ' wk ago'; };
  const pips = (lv, attrs = '') => `<span class="pips" role="img" aria-label="Level ${lv} of 5">${[1, 2, 3, 4, 5].map((i) => `<span class="${i <= lv ? 'on' : ''}"></span>`).join('')}</span>`;
  const ring = (pct, size = 84, stroke = 9, color = 'var(--accent)', track = 'rgba(255,255,255,.22)') => {
    const r = (size - stroke) / 2, c = 2 * Math.PI * r;
    return `<span class="ring" style="width:${size}px;height:${size}px"><svg width="${size}" height="${size}"><circle cx="${size / 2}" cy="${size / 2}" r="${r}" fill="none" stroke="${track}" stroke-width="${stroke}"/><circle cx="${size / 2}" cy="${size / 2}" r="${r}" fill="none" stroke="${color}" stroke-width="${stroke}" stroke-linecap="round" stroke-dasharray="${c}" stroke-dashoffset="${c * (1 - pct / 100)}"/></svg><span style="font-size:${size / 3.6}px">${pct}%</span></span>`;
  };
  const lvbar = (have, need) => `<div class="lvbar" role="img" aria-label="Current level ${have}, target ${need}"><i style="width:${have * 20}%"></i><b style="left:${need * 20}%"></b></div>`;
  const dirMeta = {
    vertical: { label: 'Vertical · grow up', icon: 'up' }, horizontal: { label: 'Horizontal · switch track', icon: 'swap' },
    newstack: { label: 'New stack', icon: 'refresh' }, project: { label: 'Project', icon: 'flag' }, custom: { label: 'Custom goal', icon: 'target' }
  };
  const role = (id) => E.goalTemplate(id);
  const needsGoal = (title) => `<div class="card"><div class="empty">${ic('target')}<h3>No goal yet for ${esc(user().name.split(' ')[0])}</h3><p>${esc(title)}</p><a class="btn primary" href="#/goal">Set a goal ${ic('right')}</a></div></div>`;

  function toast(msg, icon = 'check') {
    const el = document.createElement('div');
    el.className = 'toast'; el.innerHTML = ic(icon) + '<span>' + esc(msg) + '</span>';
    $('#toasts').appendChild(el);
    setTimeout(() => el.remove(), 4200);
  }
  const afterMutation = (d, prefix = 'Path updated') => { save(); if (d) toast(prefix + ': ' + E.describeDiff(d), 'refresh'); render(); };

  /* ───────── shell ───────── */
  const NAV = [
    ['overview', 'Overview', 'home'], ['sep', 'Your journey'], ['profile', 'Skill profile', 'user'], ['goal', 'Goal', 'target'],
    ['gap', 'Gap analysis', 'layers'], ['path', 'Learning path', 'route'], ['progress', 'Progress', 'trend'], ['sep', 'Manage'],
    ['team', 'Team & skills', 'users']
  ];
  function renderShell() {
    const u = user(), st = E.stats(u);
    const counts = { profile: st.skillCount, gap: u.goal ? E.gaps(u).filter((g) => g.delta > 0).length : '', path: st.plan ? st.plan.todo.length : '', progress: st.plan ? st.pct + '%' : '' };
    $('#side').innerHTML = `
      <div class="brand"><span class="brand-mark">${ic('route')}</span>Waypoint</div>
      <nav class="nav" aria-label="Sections">${NAV.map(([id, label, icon]) => id === 'sep' ? `<div class="sep">${label}</div>` :
        `<a href="#/${id}" ${ui.view === id ? 'aria-current="page"' : ''}>${ic(icon)}<span>${label}</span>${counts[id] !== undefined && counts[id] !== '' ? `<span class="num">${counts[id]}</span>` : ''}</a>`).join('')}</nav>
      <div class="side-foot"><span>Demo data · stored in your browser only.</span><button class="btn sm" data-act="reset-demo">${ic('refresh')} Reset demo</button></div>`;
    const dark = document.documentElement.dataset.theme === 'dark' || (!document.documentElement.dataset.theme && matchMedia('(prefers-color-scheme: dark)').matches);
    $('#top').innerHTML = `
      <div class="grow row wrap">${u.goal ? `<span class="chip brand">${ic(dirMeta[u.goal.direction] ? dirMeta[u.goal.direction].icon : 'target')} ${esc(u.goal.title)}</span><span class="crumb">${st.pct}% complete</span>` : '<span class="crumb">No goal selected</span>'}</div>
      <button class="btn accent" data-act="coach-open">${ic('sparkles')} Ask the coach</button>
      <button class="btn icon ghost" data-act="toggle-theme" aria-label="Toggle dark mode">${ic(dark ? 'sun' : 'moon')}</button>
      <div class="who"><button class="who-btn" data-act="toggle-menu" aria-haspopup="true" aria-expanded="${ui.menu}">${avatar(u)}<span>${esc(u.name.split(' ')[0])}</span></button>
      ${ui.menu ? `<div class="menu" role="menu">${state.users.map((x) => `<button role="menuitem" data-act="switch-user" data-id="${x.id}" ${x.id === u.id ? 'aria-current="true"' : ''}>${avatar(x)}<span class="grow"><b>${esc(x.name)}</b><br><span class="muted" style="font-size:12.5px">${esc(role(x.roleId) ? role(x.roleId).title : 'No role')} → ${esc(x.goal ? x.goal.title : 'no goal')}</span></span></button>`).join('')}<hr><button data-act="go-team">${ic('users')} Manage users…</button></div>` : ''}</div>`;
  }

  /* ───────── overview ───────── */
  function vOverview(u) {
    const first = u.name.split(' ')[0];
    if (!u.goal) return `<div class="page-head"><div><div class="eyebrow">Welcome</div><h1>Hi ${esc(first)}, where to next?</h1><p>Start by choosing a goal — a role, a new stack or a project — and Waypoint will show the gap and build a path.</p></div></div>${needsGoal('Pick a direction to begin.')}`;
    const p = E.plan(u), gaps = E.gaps(u), g = u.goal, from = role(g.fromRole);
    const rec = E.recommend(u);
    return `
    <section class="hero">
      <div><div class="row wrap" style="gap:8px"><span class="chip" style="background:rgba(255,255,255,.16);color:#fff;border:0">${ic(dirMeta[g.direction].icon)} ${dirMeta[g.direction].label}</span>${from ? `<span style="opacity:.85;font-size:14px">${esc(from.title)} → ${esc(g.title)}</span>` : ''}</div>
        <h1>${esc(g.title)}</h1>
        <p>${p.next ? `Next up: <b>${esc(p.next.skillName)} — ${esc(p.next.label)}</b>. About ${p.remaining} h left, ready around <b>${fmtDate(p.eta)}</b> at ${p.pace} h/week.` : 'Every step is done — time to demo your capstone.'}</p>
        <div class="row wrap" style="margin-top:16px"><a class="btn primary" href="#/path">${ic('route')} Open learning path</a><a class="btn" href="#/goal">${ic('swap')} Change goal</a></div></div>
      ${ring(p.pct, 112, 11, '#ff8a6b')}
    </section>
    <nav class="journey" aria-label="Core flow">
      ${[['profile', 'Skill profile', Object.keys(u.skills).length + ' skills'], ['goal', 'Goal', g.title], ['gap', 'Gap analysis', gaps.filter((x) => x.delta > 0).length + ' gaps'], ['path', 'Learning path', p.todo.length + ' steps left'], ['progress', 'Progress', p.pct + '% done']]
        .map(([id, t, s], i) => `<a href="#/${id}"><span class="tick">${ic('check')}</span><small>Step ${i + 1}</small><b>${t}</b><small>${esc(s)}</small></a>`).join('')}
    </nav>
    <div class="grid g2">
      <div class="card"><div class="card-head"><h2>Up next</h2><a href="#/path" class="btn sm ghost">Full path ${ic('chev')}</a></div>
        <div class="mini-list">${p.todo.slice(0, 3).map((s, i) => `<div class="mini"><button class="check" data-act="toggle-step" data-id="${s.id}" aria-label="Mark ${esc(s.skillName + ' ' + s.label)} done">${ic('check')}</button><div class="grow"><b>${esc(s.skillName)}</b> — ${esc(s.label)}<div class="muted" style="font-size:13px">${esc(s.desc)}</div></div><span class="chip">${s.hours} h</span></div>`).join('') || '<p class="muted">Nothing left — nice work.</p>'}</div></div>
      <div class="card"><div class="card-head"><h2>Biggest gaps</h2><a href="#/gap" class="btn sm ghost">All gaps ${ic('chev')}</a></div>
        <div class="stack">${gaps.filter((x) => x.delta > 0).slice(0, 4).map((x) => `<div><div class="row spread" style="margin-bottom:6px"><b>${esc(x.name)}</b><span class="muted" style="font-size:13px">L${x.have} → L${x.need}</span></div>${lvbar(x.have, x.need)}</div>`).join('') || '<p class="muted">No gaps — you meet every target.</p>'}</div></div>
      <div class="card" style="grid-column:1/-1"><div class="card-head"><h2>Coach suggestion</h2><span class="chip brand">${ic('sparkles')} Agent</span></div>
        <p>${p.next ? `Based on your pace, finishing <b>${esc(p.next.skillName)}</b> this week keeps you on track. Ask me to re-plan if the week gets busy.` : 'You’re done! Pick your next goal.'}</p>
        <div class="row wrap" style="margin-top:12px"><button class="btn sm" data-act="coach-q" data-q="What should I do next?">What should I do next?</button><button class="btn sm" data-act="coach-q" data-q="I only have 4 hours a week">Re-plan for 4 h/week</button></div></div>
    </div>
    ${discoverBlock(u)}`;
  }

  /* ───────── skill picker ───────── */
  const picker = (ctx, ph) => `<div class="picker"><label class="sr" for="pk-${ctx}">${esc(ph)}</label><input id="pk-${ctx}" type="text" data-skill-search="${ctx}" placeholder="${esc(ph)}" autocomplete="off"><div class="picker-results" data-results="${ctx}"></div></div>`;
  function excludeFor(ctx) {
    const u = user();
    if (ctx === 'profile') return new Set(Object.keys(u.skills).map(Number));
    if (ctx === 'draft') return new Set(Object.keys(ui.wiz.draft ? ui.wiz.draft.targets : {}).map(Number));
    return new Set(u.goal ? Object.keys(u.goal.targets).map(Number) : []);
  }
  function fillResults(input) {
    const ctx = input.dataset.skillSearch, box = $(`[data-results="${ctx}"]`);
    const res = E.searchSkills(input.value, excludeFor(ctx), 8);
    const q = input.value.trim(), exact = q && [...WP.SKILLS, ...WP.customSkills].some((x) => x.name.toLowerCase() === q.toLowerCase());
    const mk = q && !exact ? `<button class="pick" data-act="pick-custom" data-ctx="${ctx}" data-name="${esc(q)}">${ic('plus')}Create “${esc(q)}” as a custom skill</button>` : '';
    box.innerHTML = mk + (res.length ? res.map((s) => `<button class="pick" data-act="pick-skill" data-ctx="${ctx}" data-id="${s.id}">${ic('plus')}${esc(s.name)}${s.parent_id ? `<span style="opacity:.7;font-weight:500"> · ${esc(E.name(s.parent_id))}</span>` : ''}</button>`).join('') : (mk ? '' : '<span class="muted" style="font-size:13px">No matching skills in the graph.</span>'));
  }

  /* ───────── profile ───────── */
  function vProfile(u) {
    const roles = WP.GOALS.filter((g) => g.kind === 'role');
    const rows = Object.entries(u.skills).map(([id, s]) => ({ id: +id, ...s })).sort((a, b) => b.level - a.level || E.name(a.id).localeCompare(E.name(b.id)));
    return `
    <div class="page-head"><div><div class="eyebrow">Step 1 · Skill profile</div><h1>${esc(u.name)}’s skills</h1><p>Rate each skill honestly — levels drive the gap analysis. Completing path steps raises them automatically.</p></div>
      <div class="row">${avatar(u, true)}</div></div>
    <div class="grid" style="grid-template-columns:300px minmax(0,1fr);align-items:start" id="profile-grid">
      <div class="stack">
        <div class="card"><h3 style="margin-bottom:12px">About</h3><div class="stack">
          <label class="field">Name<input type="text" data-field="name" value="${esc(u.name)}"></label>
          <label class="field">Current role<select data-field="roleId"><option value="">— not set —</option>${roles.map((r) => `<option value="${r.id}" ${u.roleId === r.id ? 'selected' : ''}>${esc(r.title)}</option>`).join('')}</select></label>
          <label class="field">Years of experience<input type="number" min="0" max="50" data-field="years" value="${u.years}"></label></div></div>
        <div class="card soft"><h3>Goal</h3><p class="muted" style="margin:6px 0 12px">${u.goal ? `${esc(u.goal.title)} · ${dirMeta[u.goal.direction].label}` : 'No goal yet.'}</p><a class="btn sm" href="#/goal">${ic('target')} ${u.goal ? 'Change goal' : 'Set a goal'}</a></div>
        <div class="card soft"><h3 style="margin-bottom:8px">Level guide</h3>${[1, 2, 3, 4, 5].map((i) => `<div class="row" style="padding:3px 0">${pips(i)}<span style="font-size:13.5px"><b>${WP.LEVELS[i]}</b></span></div>`).join('')}</div>
      </div>
      <div class="card"><div class="card-head"><h2>Skills <span class="muted" style="font-weight:500">(${rows.length})</span></h2></div>
        <div style="margin-bottom:16px"><label class="field" for="pk-profile">Add a skill from the graph</label>${picker('profile', 'Search 100 skills, e.g. Kubernetes')}</div>
        ${rows.length ? `<div style="overflow-x:auto"><table class="table"><thead><tr><th>Skill</th><th>Level</th><th>Years</th><th><span class="sr">Remove</span></th></tr></thead><tbody>
        ${rows.map((r) => { const chain = E.chain(r.id), inGoal = u.goal && u.goal.targets[r.id]; return `<tr><td><div class="skill-name">${esc(E.name(r.id))} ${inGoal ? `<span class="chip brand" title="Target level ${u.goal.targets[r.id]}">goal L${u.goal.targets[r.id]}</span>` : ''}</div>${chain.length > 1 ? `<div class="skill-crumb">${chain.slice(0, -1).map((s) => esc(s.name)).join(' › ')}</div>` : ''}</td>
          <td><div class="row"><span class="pips">${[1, 2, 3, 4, 5].map((i) => `<button class="${i <= r.level ? 'on' : ''}" data-act="set-level" data-id="${r.id}" data-lv="${i}" aria-label="Set ${esc(E.name(r.id))} to ${WP.LEVELS[i]}"></button>`).join('')}</span><span class="muted" style="font-size:13px;min-width:70px">${WP.LEVELS[r.level]}</span></div></td>
          <td><input type="number" min="0" max="40" value="${r.years || 0}" data-years="${r.id}" aria-label="Years of experience with ${esc(E.name(r.id))}"></td>
          <td><button class="btn icon ghost danger" data-act="remove-skill" data-id="${r.id}" aria-label="Remove ${esc(E.name(r.id))}">${ic('trash')}</button></td></tr>`; }).join('')}</tbody></table></div>` : `<div class="empty">${ic('user')}<p>No skills yet — add your first one above.</p></div>`}
      </div>
    </div>`;
  }

  /* ───────── goal wizard ───────── */
  function targetsFor(u, dir) {
    const cur = role(u.roleId), roles = WP.GOALS.filter((g) => g.kind === 'role' && g.id !== u.roleId);
    let list;
    if (dir === 'vertical') list = roles.filter((g) => (cur ? (g.track === cur.track && g.rank > cur.rank) || (g.ladder === 'management' && cur.ladder !== 'management') : g.rank >= 3));
    else if (dir === 'horizontal') list = roles.filter((g) => g.ladder !== 'management' && (!cur || (g.track !== cur.track && Math.abs(g.rank - cur.rank) <= 1)));
    else if (dir === 'newstack') list = WP.GOALS.filter((g) => g.kind === 'stack');
    else list = WP.GOALS.filter((g) => g.kind === 'project');
    return list.map((g) => ({ g, fit: E.fit(u, g.skills), hours: E.estimateHours(u, g.skills) })).sort((a, b) => b.fit - a.fit);
  }
  function startDraft(tpl, direction, extras = []) {
    const targets = tpl ? { ...tpl.skills } : {};
    extras.forEach((x) => { targets[x.id] = x.level; });
    ui.wiz.draft = { templateId: tpl ? tpl.id : null, kind: tpl ? tpl.kind : 'project', title: tpl ? tpl.title : ui.wiz.customName || 'My project', track: tpl ? tpl.track : null, direction: direction || 'custom', targets, pace: (user().goal && user().goal.pace) || 6 };
  }
  const STEPS = ['Direction', 'Target', 'Tune skills', 'Review'];
  function vGoal(u) {
    const w = ui.wiz, cur = role(u.roleId);
    const head = `<div class="page-head"><div><div class="eyebrow">Step 2 · Goal</div><h1>${u.goal ? 'Plan your next move' : 'Where are you heading?'}</h1><p>Move <b>up</b> in your track, <b>across</b> to a new one, learn a <b>new stack</b> or prepare for a <b>project</b> — or just describe who you want to become.</p></div>
      <div class="seg" role="group" aria-label="Goal input mode"><button data-act="wiz-mode" data-mode="guided" aria-pressed="${w.mode === 'guided'}">${ic('route')} Guided</button><button data-act="wiz-mode" data-mode="describe" aria-pressed="${w.mode === 'describe'}">${ic('sparkles')} Who do you want to become?</button></div></div>
      ${u.goal ? `<div class="agent-note ok" style="margin-bottom:16px">${ic('flag')}<span>Current goal: <b>${esc(u.goal.title)}</b> (${dirMeta[u.goal.direction].label}). Creating a new goal keeps your skill levels and finished steps.</span></div>` : ''}`;
    return head + (w.mode === 'describe' ? goalDescribe(u) : goalGuided(u, cur));
  }
  function goalDescribe(u) {
    const w = ui.wiz, res = w.ai;
    const examples = ['I want to become a cook', 'I want to build AI products using my frontend background', 'I want to lead a team of engineers and own delivery', 'I want to be the person who keeps production reliable', 'I want to learn Go and write fast backend services'];
    let out = '';
    const customHtml = (c, d) => `<div class="row spread wrap"><div><div class="muted" style="font-size:13px">Best match</div><h2>${esc(c.title)}</h2><div class="row wrap" style="margin-top:6px"><span class="chip accent">${ic('swap')} Career change · outside tech</span>${c.generic ? '<span class="chip warn">Generic starter plan</span>' : '<span class="chip ok">Curated blueprint</span>'}</div></div><div style="min-width:150px"><div class="muted" style="font-size:13px;margin-bottom:5px">Confidence ${Math.round(d.confidence * 100)}%</div><div class="conf"><i style="width:${d.confidence * 100}%"></i></div></div></div>
      <ul style="margin:14px 0 0;padding-left:20px;display:grid;gap:6px">${d.reasons.map((r) => `<li>${md(r)}</li>`).join('')}</ul><hr>
      <div class="muted" style="font-size:13px;margin-bottom:4px">Proposed skills (editable next)</div>${c.skills.map((x) => `<div class="row spread" style="padding:7px 0;border-bottom:1px solid var(--line)"><span><b>${esc(x.name)}</b><br><span class="muted" style="font-size:13px">${esc(x.why)}</span></span><span class="chip">L${x.level} ${WP.LEVELS[x.level]}</span></div>`).join('')}
      <div class="row wrap" style="margin-top:16px"><button class="btn primary" data-act="wiz-use-custom">Tune this goal ${ic('right')}</button></div>`;
    if (w.loading) out = `<div class="card flat row"><span class="spin"></span><span>The agent is reading your goal and comparing it with your skill profile <span class="dots"><i></i><i></i><i></i></span></span></div>`;
    else if (res) {
      const d = res.data, tpl = d.goalId && role(d.goalId);
      out = `${res.source === 'fallback' ? `<div class="agent-note">${ic('alert')}<div><b>Agent unavailable — using offline keyword matching.</b><br><span class="muted">${esc(res.error)}. You can still continue; results are less personalised.</span><div style="margin-top:8px"><button class="btn sm" data-act="wiz-ask">${ic('refresh')} Retry with agent</button></div></div></div>` : `<div class="agent-note ok">${ic('sparkles')}<span><b>Agent’s read</b> · simulated LLM answered using your profile.</span></div>`}
      <div class="card" style="margin-top:12px">${d.custom ? customHtml(d.custom, d) : tpl ? `<div class="row spread wrap"><div><div class="muted" style="font-size:13px">Best match</div><h2>${esc(tpl.title)}</h2><div class="row" style="margin-top:6px"><span class="chip brand">${ic(dirMeta[d.direction].icon)} ${dirMeta[d.direction].label}</span><span class="chip">${E.fit(u, tpl.skills)}% already covered</span></div></div><div style="min-width:150px"><div class="muted" style="font-size:13px;margin-bottom:5px">Confidence ${Math.round(d.confidence * 100)}%</div><div class="conf"><i style="width:${d.confidence * 100}%"></i></div></div></div>
        <ul style="margin:14px 0 0;padding-left:20px;display:grid;gap:6px">${d.reasons.map((r) => `<li>${md(r)}</li>`).join('')}</ul>
        ${d.extras.length ? `<hr><div class="muted" style="font-size:13px;margin-bottom:8px">The agent suggests adding</div>${d.extras.map((x) => `<label class="row" style="padding:4px 0"><input type="checkbox" data-extra="${x.id}" data-lv="${x.level}" checked><span><b>${esc(E.name(x.id))}</b> <span class="muted">— ${esc(x.why)}</span></span></label>`).join('')}` : ''}
        <div class="row wrap" style="margin-top:16px"><button class="btn primary" data-act="wiz-use-ai" data-id="${tpl.id}" data-dir="${d.direction}">Tune this goal ${ic('right')}</button>${d.alternatives.map((id) => `<button class="btn sm" data-act="wiz-use-ai" data-id="${id}" data-dir="${role(id).kind === 'role' ? 'horizontal' : role(id).kind === 'stack' ? 'newstack' : 'project'}">or ${esc(role(id).title)}</button>`).join('')}</div>`
        : `<p>${esc(d.reasons[0])}</p>`}</div>`;
    }
    return `<div class="grid" style="grid-template-columns:minmax(0,1.3fr) minmax(0,1fr);align-items:start" id="desc-grid"><div class="stack">
      <div class="card"><label class="field" for="wiz-text">Who do you want to become?</label>
        <textarea id="wiz-text" data-field="wiz-text" placeholder="e.g. I want to become a cook — or build AI products using my frontend background…">${esc(ui.wiz.text)}</textarea>
        <div class="row wrap" style="margin-top:10px">${examples.map((t) => `<button class="chip" data-act="wiz-example" data-text="${esc(t)}">${esc(t)}</button>`).join('')}</div>
        <div class="row spread wrap" style="margin-top:14px"><label class="toggle"><input type="checkbox" data-act="toggle-outage" ${A.cfg.simulateOutage ? 'checked' : ''}> Simulate LLM outage (shows the fallback)</label><button class="btn primary" data-act="wiz-ask" ${w.loading ? 'disabled' : ''}>${ic('sparkles')} Ask the agent</button></div></div>
      ${out}</div>
      <div class="card soft"><h3>How this works</h3><p class="muted" style="margin-top:8px">The agent compares your words with ${WP.GOALS.length} role, stack and project templates and with the skills already in your profile. It proposes a goal, explains why, and suggests extra skills you can accept or ignore.</p><hr><p class="muted" style="font-size:13.5px">If the model is slow or down, Waypoint retries once and then falls back to deterministic keyword matching — and says so — so the flow never blocks.</p></div></div>`;
  }
  function goalGuided(u, cur) {
    const w = ui.wiz;
    const stepper = `<div class="stepper" role="list">${STEPS.map((s, i) => `<button role="listitem" class="${w.step === i + 1 ? 'cur' : w.step > i + 1 ? 'done' : ''}" data-act="wiz-step" data-step="${i + 1}" ${i + 1 > w.step && !(w.draft) ? 'disabled' : ''}><span class="n">${w.step > i + 1 ? ic('check') : i + 1}</span>${s}</button>`).join('')}</div>`;
    let body = '';
    if (w.step === 1) {
      body = `<div class="card soft row wrap" style="margin-bottom:16px">${ic('pin')}<span>You are here: <b>${cur ? esc(cur.title) : 'role not set'}</b>${u.years ? ` · ${u.years} yrs` : ''}</span><a class="btn sm ghost" href="#/profile">Edit</a></div>
        <div class="grid g4">${[['vertical', 'Move up', 'Go deeper in your own track: senior, architect, tech lead.'], ['horizontal', 'Move across', 'Switch to an adjacent track and reuse what transfers.'], ['newstack', 'Learn a new stack', 'Pick up a language or framework you haven’t used.'], ['project', 'Prepare a project', 'Get exactly the skills a specific project needs.']]
          .map(([d, t, s]) => `<button class="dir-card" data-act="wiz-dir" data-dir="${d}" aria-pressed="${w.direction === d}"><span class="big">${ic(dirMeta[d].icon)}</span><h3>${t}</h3><span class="muted" style="font-size:13.5px">${s}</span></button>`).join('')}</div>`;
    } else if (w.step === 2) {
      const list = targetsFor(u, w.direction);
      const ladder = w.direction === 'vertical' && cur ? WP.GOALS.filter((g) => g.kind === 'role' && g.track === cur.track).sort((a, b) => b.rank - a.rank) : null;
      body = `<div class="grid" style="grid-template-columns:${ladder ? '260px ' : ''}minmax(0,1fr);align-items:start" id="target-grid">
        ${ladder ? `<div class="card"><h3 style="margin-bottom:10px">Your ladder · ${esc(WP.TRACKS[cur.track].label)}</h3><div class="ladder">${ladder.map((g) => `<div class="rung ${g.id === cur.id ? 'here' : g.rank > cur.rank ? 'up' : ''}">${g.id === cur.id ? ic('pin') : g.rank > cur.rank ? ic('up') : ''}${esc(g.title)}</div>`).join('')}<div class="rung up">${ic('users')} Management: Tech Lead / EM</div></div></div>` : ''}
        <div class="stack">${list.map(({ g, fit, hours }) => {
          const have = Object.keys(g.skills).filter((id) => E.level(u, +id) > 0).slice(0, 4).map((id) => E.name(id));
          return `<button class="target" data-act="wiz-target" data-id="${g.id}" aria-pressed="${w.targetId === g.id}">${ring(fit, 58, 7, 'var(--ok)', 'var(--line)')}<span><b style="font-family:var(--f-display);font-size:17px">${esc(g.title)}</b> ${g.kind === 'role' ? `<span class="chip">${esc(WP.TRACKS[g.track].label)}</span>` : `<span class="chip accent">${g.kind}</span>`}<br><span class="muted" style="font-size:13.5px">${esc(g.blurb)}</span>${have.length ? `<br><span style="font-size:12.5px" class="muted">Transfers: ${have.map(esc).join(', ')}</span>` : ''}</span><span style="text-align:right"><b>~${hours} h</b><br><span class="muted" style="font-size:12.5px">${Object.keys(g.skills).length} skills</span></span></button>`;
        }).join('') || '<div class="card empty">No matching targets from your current role. Try another direction.</div>'}
        ${w.direction === 'project' ? `<div class="card flat"><h3 style="margin-bottom:8px">Or define your own project</h3><div class="row"><input type="text" data-field="custom-name" placeholder="Project name" value="${esc(w.customName)}" aria-label="Custom project name"><button class="btn" data-act="wiz-custom">Start from scratch</button></div></div>` : ''}</div></div>`;
    } else if (w.step === 3 && w.draft) {
      const d = w.draft, ents = Object.entries(d.targets).map(([id, n]) => ({ id: +id, n, have: E.level(u, +id) })).sort((a, b) => (b.n - b.have) - (a.n - a.have));
      const hours = E.estimateHours(u, d.targets), weeks = Math.ceil(hours / d.pace);
      body = `<div class="grid" style="grid-template-columns:minmax(0,1fr) 300px;align-items:start" id="tune-grid"><div class="card"><div class="card-head"><div><h2>${esc(d.title)}</h2><span class="muted" style="font-size:13.5px">Add or remove skills and adjust the level you want to reach.</span></div></div>
        <div style="margin-bottom:14px">${picker('draft', 'Add a skill to this goal…')}</div>
        ${ents.length ? ents.map((x) => `<div class="gap-row" style="grid-template-columns:minmax(120px,1fr) minmax(100px,1fr) auto auto"><div><b>${esc(E.name(x.id))}</b><div class="skill-crumb">you: L${x.have} · ${WP.LEVELS[x.have]}</div></div>${lvbar(x.have, x.n)}<div class="stepper-num"><button data-act="draft-level" data-id="${x.id}" data-d="-1" aria-label="Lower target for ${esc(E.name(x.id))}">−</button><span>L${x.n} ${WP.LEVELS[x.n]}</span><button data-act="draft-level" data-id="${x.id}" data-d="1" aria-label="Raise target for ${esc(E.name(x.id))}">+</button></div><button class="btn icon ghost danger" data-act="draft-remove" data-id="${x.id}" aria-label="Remove ${esc(E.name(x.id))}">${ic('x')}</button></div>`).join('') : '<div class="empty"><p>No skills yet — search above to add some.</p></div>'}
        ${d.templateId ? `<div style="margin-top:12px"><button class="btn sm ghost" data-act="draft-reset">${ic('refresh')} Reset to template</button></div>` : ''}</div>
        <div class="card sticky" style="top:90px"><h3>Live estimate</h3><div class="summary" style="margin:12px 0"><div class="stat"><b>${ents.filter((x) => x.n > x.have).length}</b><span>gaps</span></div><div class="stat"><b>${hours} h</b><span>total</span></div><div class="stat"><b>${weeks} wk</b><span>at pace</span></div></div>
        <label class="field">Hours per week: <b style="color:var(--ink)" id="pace-out">${d.pace}</b><input type="range" min="1" max="20" value="${d.pace}" data-field="draft-pace"></label>
        <button class="btn primary" style="width:100%;margin-top:14px;justify-content:center" data-act="wiz-step" data-step="4" ${ents.length ? '' : 'disabled'}>Review ${ic('right')}</button></div></div>`;
    } else if (w.step === 4 && w.draft) {
      const d = w.draft, copy = JSON.parse(JSON.stringify(u));
      E.applyGoal(copy, { ...d, templateId: d.templateId });
      const p = E.plan(copy), gaps = E.gaps(copy);
      body = `<div class="card"><div class="row spread wrap"><div><div class="eyebrow">Review</div><h2>${esc(d.title)}</h2><span class="chip brand" style="margin-top:6px">${ic(dirMeta[d.direction].icon)} ${dirMeta[d.direction].label}</span></div>${ring(E.fit(u, d.targets), 84, 9, 'var(--ok)', 'var(--line)')}</div><hr>
        <div class="grid g4"><div class="tile"><b>${gaps.filter((g) => g.delta > 0).length}</b><span>skills to build</span></div><div class="tile"><b>${gaps.filter((g) => g.status === 'met').length}</b><span>already met</span></div><div class="tile"><b>${p.todo.length}</b><span>path steps</span></div><div class="tile"><b>${p.weeks} wk</b><span>${d.pace} h/week</span></div></div>
        <p class="muted" style="margin:14px 0 4px">Your path will have ${[1, 2, 3].map((n) => p.steps.filter((s) => s.phase === n).length ? `${p.steps.filter((s) => s.phase === n).length} steps in phase ${n}` : '').filter(Boolean).join(', ')} and a capstone.</p>
        <div class="row wrap" style="margin-top:16px"><button class="btn primary" data-act="wiz-create">${ic('check')} Create my path</button><button class="btn" data-act="wiz-step" data-step="3">Back to tune</button></div></div>`;
    }
    const nav = w.step > 1 && w.step < 4 ? `<div class="row" style="margin-top:18px"><button class="btn" data-act="wiz-step" data-step="${w.step - 1}">Back</button>${w.step === 2 ? `<button class="btn primary" data-act="wiz-next2" ${w.targetId ? '' : 'disabled'}>Tune skills ${ic('right')}</button>` : ''}</div>` : '';
    return stepper + body + nav;
  }

  /* ───────── gap analysis ───────── */
  function vGap(u) {
    if (!u.goal) return needsGoal('The gap is calculated against a goal.');
    const gaps = E.gaps(u), f = ui.gapFilter, t = u.goal.targets;
    const cnt = (s) => gaps.filter((g) => g.status === s).length;
    const shown = gaps.filter((g) => f === 'all' || g.status === f);
    const roots = new Map();
    for (const s of WP.SKILLS) { const r = E.root(s.id); if (!roots.has(r.id)) roots.set(r.id, []); roots.get(r.id).push(s); }
    const touched = [...roots.entries()].filter(([, list]) => list.some((s) => t[s.id] || u.skills[s.id])).sort((a, b) => b[1].filter((s) => t[s.id]).length - a[1].filter((s) => t[s.id]).length);
    const st = (id) => (t[id] ? (E.level(u, id) >= t[id] ? 'ok' : E.level(u, id) > 0 ? 'warn' : 'bad') : u.skills[id] ? 'na' : '');
    return `
    <div class="page-head"><div><div class="eyebrow">Step 3 · Gap analysis</div><h1>${esc(u.goal.title)}: what’s missing</h1><p>Targets come from the goal template and the skill graph. Add, remove or re-level any skill — the path updates and tells you what changed.</p></div><button class="btn" data-act="gap-reset">${ic('refresh')} Reset to template</button></div>
    <div class="tiles"><div class="tile"><b>${gaps.length}</b><span>skills required</span></div><div class="tile ok"><b>${cnt('met')}</b><span>already met</span></div><div class="tile warn"><b>${cnt('upgrade')}</b><span>to upgrade</span></div><div class="tile bad"><b>${cnt('missing')}</b><span>missing</span></div><div class="tile"><b>${E.fit(u, t)}%</b><span>goal fit</span></div></div>
    <div class="card"><div class="card-head wrap"><div class="seg" role="group" aria-label="Filter">${[['all', 'All'], ['missing', 'Missing'], ['upgrade', 'Upgrade'], ['met', 'Met']].map(([k, l]) => `<button data-act="gap-filter" data-f="${k}" aria-pressed="${f === k}">${l}</button>`).join('')}</div><div style="min-width:260px;flex:1;max-width:380px">${picker('goal', 'Add a skill to this goal…')}</div></div>
      ${shown.map((g) => { const ex = ui.explain[g.id]; return `<div class="gap-row"><div><div class="skill-name">${esc(g.name)}</div><div class="skill-crumb">${g.chain.length > 1 ? g.chain.slice(0, -1).map((s) => esc(s.name)).join(' › ') : E.isCustom(g.id) ? 'custom skill' : 'root skill'}</div></div>
        <div><div class="row spread" style="font-size:12.5px;margin-bottom:4px" class="muted"><span class="muted">You: L${g.have} ${WP.LEVELS[g.have]}</span><span class="muted">Target: L${g.need}</span></div>${lvbar(g.have, g.need)}</div>
        <span class="chip ${g.status === 'met' ? 'ok' : g.status === 'upgrade' ? 'warn' : 'bad'}">${g.status === 'met' ? 'Met' : g.status === 'upgrade' ? '+' + g.delta + ' level' + (g.delta > 1 ? 's' : '') : 'Missing'}</span>
        <div class="row"><div class="stepper-num"><button data-act="gap-step" data-id="${g.id}" data-d="-1" aria-label="Lower target for ${esc(g.name)}">−</button><span>L${g.need}</span><button data-act="gap-step" data-id="${g.id}" data-d="1" aria-label="Raise target for ${esc(g.name)}">+</button></div><button class="btn sm" data-act="gap-explain" data-id="${g.id}">${ic('sparkles')} Why?</button><button class="btn icon ghost danger" data-act="gap-remove" data-id="${g.id}" aria-label="Remove ${esc(g.name)} from goal">${ic('x')}</button></div>
        ${ex ? `<div class="explain">${ex.loading ? `<span class="spin"></span> Asking the agent…` : `${md(ex.text)}${ex.source === 'fallback' ? `<div class="muted" style="font-size:12.5px;margin-top:6px">${ic('alert')} Offline mode — short rule-based answer. <button class="btn sm ghost" data-act="gap-explain" data-id="${g.id}">Retry</button></div>` : ''}`}</div>` : ''}</div>`; }).join('') || '<div class="empty"><p>Nothing in this filter.</p></div>'}
    </div>
    <div class="sec-title"><h2>Skill graph</h2><div class="legend"><span><i class="dot ok"></i>met</span><span><i class="dot warn"></i>upgrade</span><span><i class="dot bad"></i>missing</span><span><i class="dot na"></i>have, not needed</span></div></div>
    <div class="tree">${Object.keys(t).map(Number).some(E.isCustom) ? `<div class="tree-col"><h4><span>Custom skills</span><span class="muted" style="font-weight:500;font-size:12px">${Object.keys(t).map(Number).filter(E.isCustom).length} in goal</span></h4>${Object.keys(t).map(Number).filter(E.isCustom).map((id) => `<div class="node"><i class="dot ${st(id)}"></i><span>${esc(E.name(id))}</span></div>`).join('')}</div>` : ''}${touched.map(([rid, list]) => { const r = E.skill(rid); return `<div class="tree-col"><h4><span>${esc(r.name)}</span><span class="muted" style="font-weight:500;font-size:12px">${list.filter((s) => t[s.id]).length} in goal</span></h4>
      ${list.filter((s) => s.id === rid || t[s.id] || u.skills[s.id]).map((s) => `<div class="node ${s.id === rid ? '' : 'child'}"><i class="dot ${st(s.id)}"></i><span>${esc(s.name)}</span></div>`).join('')}</div>`; }).join('')}</div>`;
  }

  /* ───────── learning path ───────── */
  function stepRow(s) {
    const cls = ['step', s.next ? 'is-next' : '', s.done || s.known ? 'finished' : ''].join(' ');
    const btn = s.known ? `<button class="check known" disabled title="Your profile is already at this level" aria-label="Already at this level">${ic('check')}</button>`
      : `<button class="check ${s.done ? 'on' : ''}" data-act="toggle-step" data-id="${s.id}" aria-pressed="${s.done}" aria-label="${s.done ? 'Mark not done' : 'Mark done'}: ${esc(s.skillName + ' ' + s.label)}">${ic('check')}</button>`;
    return `<div class="${cls}">${btn}<div><div class="st-title">${esc(s.label)} <span class="type ${s.type}">${s.type}</span> ${s.next ? '<span class="chip accent">Up next</span>' : ''}${s.known ? '<span class="chip">Already at this level</span>' : ''}</div><div class="st-desc">${esc(s.desc)}${s.done ? ` · <span style="color:var(--ok)">done ${fmtDate(s.doneAt)}</span>` : ''}</div></div><div class="muted nowrap">${s.known ? '—' : '~' + s.hours + ' h'}</div></div>`;
  }
  function vPath(u) {
    if (!u.goal) return needsGoal('The path is generated from your gap.');
    const p = E.plan(u), last = (u.changes || [])[0];
    const showChange = last && ui.dismissed !== last.at && last.label.indexOf('Goal set') !== 0 && Date.now() - last.at < 864e5 * 3;
    const phases = [1, 2, 3].map((n) => {
      const steps = p.steps.filter((s) => s.phase === n);
      if (!steps.length) return '';
      const groups = []; steps.forEach((s) => { let g = groups.find((x) => x.id === s.skillId); if (!g) groups.push((g = { id: s.skillId, name: s.skillName, steps: [] })); g.steps.push(s); });
      const done = steps.filter((s) => !s.todo).length;
      return `<section class="phase"><div class="phase-head"><span class="pn">${n}</span><h2>${E.PHASES[n].name}</h2><span class="muted">${E.PHASES[n].hint}</span><span class="chip ${done === steps.length ? 'ok' : ''}" style="margin-left:auto">${done}/${steps.length} done</span></div>
        <div class="timeline">${groups.map((g) => { const lv = g.steps.map((s) => s.level); return `<div class="skill-block ${g.steps.every((s) => !s.todo) ? 'all-done' : ''}"><div class="row spread wrap" style="margin-bottom:4px"><div class="row"><h3>${esc(g.name)}</h3><span class="chip">L${Math.min(...lv) - 1} → L${Math.max(...lv)}</span></div><button class="btn sm ghost" data-act="find-resources" data-id="${g.id}">${ic('compass')} Resources</button></div>${g.steps.map(stepRow).join('')}</div>`; }).join('')}</div></section>`;
    }).join('');
    const cap = p.steps.find((s) => s.id === 'cap');
    return `
    <div class="page-head"><div><div class="eyebrow">Step 4 · Learning path</div><h1>Your path to ${esc(u.goal.title)}</h1><p>Steps are ordered so fundamentals come first and each skill levels up in sequence. Tick a step when it’s done — your profile levels update.</p></div>
      <div class="row wrap"><button class="btn" data-act="coach-q" data-q="I only have 4 hours a week">${ic('sparkles')} Re-plan with agent</button></div></div>
    ${showChange ? `<div class="banner" role="status">${ic('refresh')}<div class="grow"><b>Path updated · ${esc(last.label)}</b><br><span class="muted">${esc(last.summary)}. Your ${p.done.length} finished steps were kept.</span></div><button class="btn sm ghost" data-act="dismiss-change" data-at="${last.at}">Dismiss</button></div>` : ''}
    <div class="card"><div class="summary">${ring(p.pct, 72, 8, 'var(--accent)', 'var(--line)')}<div class="stat"><b>${p.todo.length}</b><span>steps left</span></div><div class="stat"><b>${p.remaining} h</b><span>remaining</span></div><div class="stat"><b>${p.weeks} wk</b><span>→ ${fmtDate(p.eta)}</span></div>
      <label class="field" style="margin-left:auto;min-width:200px">Pace: <b style="color:var(--ink)">${p.pace} h / week</b><input type="range" min="1" max="20" value="${p.pace}" data-field="pace"></label></div></div>
    ${phases}
    ${cap ? `<div class="capstone"><span class="avatar lg" style="background:var(--accent)">${ic('flag')}</span><div><div class="eyebrow" style="margin:0">Phase 4 · Capstone</div><h3>${esc(cap.desc)}</h3></div><div>${cap.todo ? `<button class="btn primary" data-act="toggle-step" data-id="cap">${ic('check')} Mark done</button>` : `<span class="chip ok">${ic('check')} Done</span>`}</div></div>` : ''}`;
  }

  /* ───────── progress ───────── */
  function vProgress(u) {
    if (!u.goal) return needsGoal('Progress is measured against your path.');
    const p = E.plan(u), wk = E.weeklyHours(u), max = Math.max(1, ...wk), gaps = E.gaps(u);
    const recent = Object.entries(u.done).sort((a, b) => b[1].at - a[1].at).slice(0, 5);
    const after = p.todo.slice(1, 3);
    const w = ui.whatif;
    const targets = Object.keys(u.goal.targets).map(Number);
    let pv = null;
    if (w.action === 'remove' && w.skillId) pv = E.preview(u, (c) => { delete c.goal.targets[w.skillId]; delete c.goal.baseline[w.skillId]; });
    else if (w.action === 'add' && w.skillId) pv = E.preview(u, (c) => { c.goal.baseline[w.skillId] = E.level(c, +w.skillId); c.goal.targets[w.skillId] = 3; });
    else if (w.action === 'pace' && w.pace) pv = E.preview(u, (c) => { c.goal.pace = +w.pace; });
    const allSk = WP.SKILLS.filter((s) => !u.goal.targets[s.id]).sort((a, b) => a.name.localeCompare(b.name));
    return `
    <div class="page-head"><div><div class="eyebrow">Step 5 · Progress check</div><h1>${p.pct}% of the way to ${esc(u.goal.title)}</h1><p>See what’s done, what’s next and what would change if you adjust the plan.</p></div></div>
    <div class="grid g3" style="margin-bottom:16px">
      <div class="card"><div class="row">${ring(p.pct, 92, 10, 'var(--accent)', 'var(--line)')}<div><b style="font-size:18px">${p.done.length} of ${p.done.length + p.todo.length} steps</b><div class="muted">${p.doneHours} h done · ${p.remaining} h left</div><div class="muted">ETA ${fmtDate(p.eta)} (${p.weeks} wk)</div></div></div></div>
      <div class="card" style="grid-column:span 2"><div class="card-head"><h3>Hours per week</h3><span class="muted" style="font-size:13px">target ${p.pace} h</span></div><div class="bars" role="img" aria-label="Hours completed in the last six weeks">${wk.map((h, i) => `<div><i style="height:${Math.max(3, (h / max) * 80)}px" title="${h} h"></i>${h ? h + 'h' : ''}<span>${i === wk.length - 1 ? 'now' : '−' + (wk.length - 1 - i) + 'w'}</span></div>`).join('')}</div></div></div>
    <div class="grid g2" style="margin-bottom:16px">
      <div class="card"><div class="card-head"><h2>What’s next</h2></div>${p.next ? `<div class="mini" style="border-color:var(--accent)"><button class="check" data-act="toggle-step" data-id="${p.next.id}" aria-label="Mark done">${ic('check')}</button><div class="grow"><span class="chip accent">Up next</span><br><b>${esc(p.next.skillName)} — ${esc(p.next.label)}</b><div class="muted" style="font-size:13px">${esc(p.next.desc)}</div></div><span class="chip">${p.next.hours} h</span></div>
        ${after.length ? `<div class="muted" style="margin:12px 0 6px;font-size:13px">Then</div>${after.map((s) => `<div class="mini" style="margin-bottom:8px">${ic('lock')}<div class="grow">${esc(s.skillName)} — ${esc(s.label)}</div><span class="muted">${s.hours} h</span></div>`).join('')}` : ''}` : '<div class="empty"><h3>All steps complete 🎉</h3><p>Pick your next goal or present your capstone.</p></div>'}</div>
      <div class="card"><div class="card-head"><h2>Skills vs. target</h2></div><div class="stack">${gaps.slice(0, 6).map((g) => `<div><div class="row spread" style="margin-bottom:5px"><b>${esc(g.name)}</b><span class="muted" style="font-size:13px">L${g.have} / L${g.need}${g.delta === 0 ? ' ✓' : ''}</span></div>${lvbar(g.have, g.need)}</div>`).join('')}</div></div></div>
    <div class="card" style="margin-bottom:16px"><div class="card-head"><div><h2>What happens if the path changes?</h2><span class="muted" style="font-size:13.5px">Preview first. Finished steps are always kept; only remaining work moves.</span></div></div>
      <div class="row wrap" style="gap:12px;align-items:flex-end">
        <div class="seg" role="group" aria-label="Change type">${[['remove', 'Drop a skill'], ['add', 'Add a skill'], ['pace', 'Change pace']].map(([k, l]) => `<button data-act="wi-action" data-a="${k}" aria-pressed="${w.action === k}">${l}</button>`).join('')}</div>
        ${w.action === 'pace' ? `<label class="field" style="min-width:180px">Hours / week<select data-field="wi-pace"><option value="">Choose…</option>${[2, 4, 6, 8, 10, 12, 15, 20].map((h) => `<option ${+w.pace === h ? 'selected' : ''}>${h}</option>`).join('')}</select></label>`
          : `<label class="field" style="min-width:220px">${w.action === 'remove' ? 'Skill to drop' : 'Skill to add'}<select data-field="wi-skill"><option value="">Choose…</option>${(w.action === 'remove' ? targets.map(E.skill).sort((a, b) => a.name.localeCompare(b.name)) : allSk).map((s) => `<option value="${s.id}" ${+w.skillId === s.id ? 'selected' : ''}>${esc(s.name)}</option>`).join('')}</select></label>`}</div>
      ${pv ? `<div class="card soft diff" style="margin-top:14px"><b>Preview</b>${pv.added.length ? `<span class="plus">+ ${pv.added.length} steps: ${esc(pv.added.slice(0, 4).map((s) => s.skillName + ' L' + s.level).join(', '))}${pv.added.length > 4 ? '…' : ''}</span>` : ''}${pv.removed.length ? `<span class="minus">− ${pv.removed.length} steps: ${esc(pv.removed.slice(0, 4).map((s) => s.skillName + ' L' + s.level).join(', '))}${pv.removed.length > 4 ? '…' : ''}</span>` : ''}
        <span>Remaining work: <b>${pv.hoursDelta >= 0 ? '+' : '−'}${Math.abs(pv.hoursDelta)} h</b> · ETA <b>${pv.weeksDelta >= 0 ? '+' : '−'}${Math.abs(pv.weeksDelta)} wk</b></span><span class="muted">${pv.keptDone} finished steps stay in your history.</span>
        <div><button class="btn primary sm" data-act="wi-apply">${ic('check')} Apply this change</button></div></div>` : ''}</div>
    <div class="grid g2"><div class="card"><div class="card-head"><h2>Recent wins</h2></div>${recent.length ? `<ul class="log">${recent.map(([id, d]) => `<li><span class="muted">${ago(d.at)}</span><span>${ic('check')} ${esc(d.label)} <span class="muted">· ${d.hours} h</span></span></li>`).join('')}</ul>` : '<p class="muted">No steps finished yet.</p>'}</div>
      <div class="card"><div class="card-head"><h2>Path change log</h2></div>${(u.changes || []).length ? `<ul class="log">${u.changes.slice(0, 5).map((c) => `<li><span class="muted">${ago(c.at)}</span><span><b>${esc(c.label)}</b><br><span class="muted">${esc(c.summary)}</span></span></li>`).join('')}</ul>` : '<p class="muted">No changes yet.</p>'}</div></div>`;
  }

  /* ───────── discover ───────── */
  const thumb = (s, a = 28) => { const h = hash(s) % 360; return `background:linear-gradient(135deg,hsl(${h} 60% 32%),hsl(${(h + a) % 360} 70% 48%))`; };
  const yt = (v) => 'https://www.youtube.com/results?search_query=' + encodeURIComponent(v.q || (v.title + ' ' + v.channel));
  const imdb = (m) => 'https://www.imdb.com/find/?q=' + encodeURIComponent(m.title + ' ' + m.year);
  function discoverBlock(u) {
    if (!u.goal) return '';
    const custom = !!u.goal.content, f = custom ? null : ui.discSkill, rec = E.recommend(u, f);
    const gaps = E.gaps(u).filter((g) => g.delta > 0);
    const p = E.plan(u);
    const mood = ui.mood || (p.next ? { read: 'learn', watch: 'learn', build: 'build', review: 'review' }[p.next.type] : 'learn');
    const lists = WP.PLAYLISTS.filter((x) => x.mood === mood);
    const pl = lists.find((x) => x.id === ui.playlist) || lists[0];
    const chips = (r) => (r.matched || []).slice(0, 3).map((m) => `<span class="chip brand">${esc(m)}</span>`).join('');
    return `
    <section id="discover" class="disc-sec" aria-label="Discover">
    <div class="page-head" style="margin-bottom:14px"><div><div class="eyebrow">Discover</div><h2 style="font-size:26px">Fuel for your path to ${esc(u.goal.title)}</h2><p>Films, videos, articles and focus music chosen for this goal${custom ? ' by the agent' : ' and the skills still on your path'}.</p></div></div>
    ${!custom && gaps.length ? `<div class="row wrap" style="margin-bottom:18px"><span class="muted">Focus on:</span><button class="chip" data-act="disc-skill" data-id="" aria-pressed="${!f}">All gaps</button>${gaps.slice(0, 10).map((g) => `<button class="chip" data-act="disc-skill" data-id="${g.id}" aria-pressed="${f === g.id}">${esc(g.name)}</button>`).join('')}</div>` : ''}
    <div class="disc"><div>
      ${rec.movies.length ? `<div class="sec-title"><span class="chip accent">${ic('film')}</span><h2>Movies &amp; series that fit the theme</h2></div><div class="poster-row">${rec.movies.map((m) => `<a class="poster" href="${imdb(m)}" target="_blank" rel="noopener"><div class="art" style="${thumb(m.title)}"><small>${m.kind} · ${m.year}</small><b>${esc(m.title)}</b></div><div class="why">${esc(m.why)}</div></a>`).join('')}</div>` : ''}
      <div class="sec-title"><span class="chip accent">${ic('play')}</span><h2>Videos &amp; tutorials</h2></div>
      <div class="vid-grid">${rec.videos.map((v) => `<a class="vid" href="${yt(v)}" target="_blank" rel="noopener"><div class="thumb" style="${thumb(v.title, 50)}"><span class="play">${ic('play')}</span><span class="chan">${esc(v.channel)}</span></div><div class="info"><b style="line-height:1.3">${esc(v.title)}</b><div class="row wrap"><span class="chip">${esc(v.type)}</span>${chips(v)}</div></div></a>`).join('') || '<p class="muted">No videos match this skill yet.</p>'}</div>
      <div class="sec-title"><span class="chip accent">${ic('book')}</span><h2>Articles &amp; docs</h2></div>
      <div class="card" style="padding:6px 16px">${rec.articles.map((a) => `<a class="art-row" href="${a.url}" target="_blank" rel="noopener"><div><b>${esc(a.title)}</b><div class="muted" style="font-size:13.5px">${esc(a.why)}</div><div class="row wrap" style="margin-top:6px"><span class="muted" style="font-size:12.5px">${esc(a.source)}</span>${chips(a)}</div></div>${ic('ext')}</a>`).join('') || '<p class="muted" style="padding:12px">No articles match this skill yet.</p>'}</div>
    </div>
    <aside class="sticky"><div class="card spotify"><div class="card-head"><h2>${ic('music')} Focus session</h2></div>
      <p class="muted" style="font-size:13.5px;margin-bottom:12px">${p.next ? `Your next step is a <b>${p.next.type}</b> step, so we picked <b>${WP.MOODS[mood]}</b> music.` : 'Pick a mood for your session.'}</p>
      <div class="mood" role="group" aria-label="Session mood">${Object.entries(WP.MOODS).map(([k, l]) => `<button data-act="mood" data-m="${k}" aria-pressed="${mood === k}">${l}</button>`).join('')}</div>
      ${lists.length > 1 ? `<div class="row wrap" style="margin-bottom:10px">${lists.map((x) => `<button class="chip" data-act="playlist" data-id="${x.id}" aria-pressed="${pl.id === x.id}">${esc(x.name)}</button>`).join('')}</div>` : ''}
      <iframe title="Spotify playlist: ${esc(pl.name)}" src="https://open.spotify.com/embed/playlist/${pl.id}?utm_source=generator" allow="autoplay; clipboard-write; encrypted-media; fullscreen; picture-in-picture" loading="lazy"></iframe>
      <p class="muted" style="font-size:13px;margin-top:10px">${esc(pl.blurb)} <a href="https://open.spotify.com/playlist/${pl.id}" target="_blank" rel="noopener">Open in Spotify</a></p></div></aside></div></section>`;
  }

  /* ───────── team ───────── */
  function vTeam(u) {
    const counts = new Map();
    state.users.forEach((x) => { new Set([...Object.keys(x.skills), ...(x.goal ? Object.keys(x.goal.targets) : [])]).forEach((id) => counts.set(+id, (counts.get(+id) || 0) + 1)); });
    const cols = [...counts.entries()].sort((a, b) => b[1] - a[1] || E.name(a[0]).localeCompare(E.name(b[0]))).slice(0, 14).map(([id]) => id);
    return `
    <div class="page-head"><div><div class="eyebrow">Manage</div><h1>Team &amp; skills</h1><p>Add people, switch between them, and compare skill levels at a glance. Dashed red cells are gaps against that person’s goal.</p></div><button class="btn primary" data-act="add-user">${ic('plus')} Add person</button></div>
    <div class="card" style="padding:6px 16px"><div style="overflow-x:auto"><table class="table"><thead><tr><th>Person</th><th>Current role</th><th>Goal</th><th>Progress</th><th>Skills</th><th><span class="sr">Actions</span></th></tr></thead><tbody>
      ${state.users.map((x) => { const s = E.stats(x); return `<tr><td><div class="row">${avatar(x)}<div><b>${esc(x.name)}</b>${x.id === u.id ? ' <span class="chip brand">viewing</span>' : ''}<div class="skill-crumb">${x.years} yrs experience</div></div></div></td><td>${esc(role(x.roleId) ? role(x.roleId).title : '—')}</td>
        <td>${x.goal ? `${esc(x.goal.title)}<div class="skill-crumb">${dirMeta[x.goal.direction].label}</div>` : '<span class="muted">No goal</span>'}</td>
        <td>${x.goal ? `<div class="row"><div class="lvbar grow" style="min-width:70px"><i style="width:${s.pct}%;background:var(--ok)"></i></div><b>${s.pct}%</b></div>` : '—'}</td><td>${s.skillCount}</td>
        <td><div class="row"><button class="btn sm" data-act="switch-user" data-id="${x.id}">Open</button><button class="btn icon ghost" data-act="edit-user" data-id="${x.id}" aria-label="Edit ${esc(x.name)}">${ic('edit')}</button><button class="btn icon ghost danger" data-act="delete-user" data-id="${x.id}" aria-label="Delete ${esc(x.name)}" ${state.users.length < 2 ? 'disabled' : ''}>${ic('trash')}</button></div></td></tr>`; }).join('')}</tbody></table></div></div>
    <div class="sec-title"><h2>Skill matrix</h2><div class="legend">${[1, 2, 3, 4, 5].map((i) => `<span><i class="dot l${i}" style="background:none;width:14px;height:14px;border-radius:4px"></i>L${i}</span>`).join('')}</div></div>
    <div class="card"><div class="heat" style="grid-template-columns:minmax(140px,auto) repeat(${cols.length},minmax(34px,1fr))"><span></span>${cols.map((id) => `<span class="h">${esc(E.name(id))}</span>`).join('')}
      ${state.users.map((x) => `<button class="who-name" data-act="switch-user" data-id="${x.id}" data-to="profile" title="Open ${esc(x.name)}’s profile">${avatar(x)}${esc(x.name.split(' ')[0])}</button>${cols.map((id) => { const lv = E.level(x, id), need = x.goal && x.goal.targets[id]; return `<span class="cell ${lv ? 'l' + lv : ''} ${need && lv < need ? 'gap' : ''}" title="${esc(x.name)} · ${esc(E.name(id))}: L${lv}${need ? ' (goal L' + need + ')' : ''}">${lv || ''}</span>`; }).join('')}`).join('')}</div></div>`;
  }
  function userModal(id) {
    const x = id && state.users.find((y) => y.id === id);
    $('#modal').innerHTML = `<div class="modal-bg" data-act="close-modal-bg"><form class="modal" id="user-form" role="dialog" aria-modal="true" aria-label="${x ? 'Edit person' : 'Add person'}"><h2>${x ? 'Edit person' : 'Add person'}</h2>
      <label class="field">Name<input type="text" name="name" required value="${esc(x ? x.name : '')}" autofocus></label>
      <label class="field">Current role<select name="roleId"><option value="">— not set —</option>${WP.GOALS.filter((g) => g.kind === 'role').map((r) => `<option value="${r.id}" ${x && x.roleId === r.id ? 'selected' : ''}>${esc(r.title)}</option>`).join('')}</select></label>
      <label class="field">Years of experience<input type="number" name="years" min="0" max="50" value="${x ? x.years : 2}"></label>
      ${x ? '' : '<label class="row"><input type="checkbox" name="seed" checked><span>Start with the typical skills for that role</span></label>'}
      <div class="row" style="justify-content:flex-end"><button type="button" class="btn" data-act="close-modal">Cancel</button><button class="btn primary" type="submit">${x ? 'Save' : 'Add person'}</button></div></form></div>`;
    $('#user-form').dataset.id = id || '';
    setTimeout(() => { const i = $('#user-form input[name=name]'); i && i.focus(); }, 30);
  }
  function confirmDelete(id) {
    const x = state.users.find((y) => y.id === id);
    $('#modal').innerHTML = `<div class="modal-bg" data-act="close-modal-bg"><div class="modal" role="alertdialog" aria-modal="true"><h2>Delete ${esc(x.name)}?</h2><p class="muted">Their skills, goal and progress will be removed from this demo.</p><div class="row" style="justify-content:flex-end"><button class="btn" data-act="close-modal">Cancel</button><button class="btn accent" data-act="confirm-delete" data-id="${id}">Delete</button></div></div></div>`;
  }

  /* ───────── coach drawer ───────── */
  function renderCoach() {
    const el = $('#coach'), u = user();
    el.classList.toggle('open', ui.coachOpen);
    el.setAttribute('aria-hidden', String(!ui.coachOpen));
    if (!ui.msgs.length) ui.msgs.push({ role: 'bot', text: `Hi ${u.name.split(' ')[0]} — I’m your path coach. Ask what to do next, why a skill is in your path, or tell me your situation and I’ll re-plan.` });
    const first = u.goal && E.gaps(u).filter((g) => g.delta > 0)[0];
    const quick = ['What should I do next?', 'I want to become a cook', 'I only have 4 hours a week'].concat(first ? ['Why ' + first.name + '?'] : []);
    el.innerHTML = `<div class="coach-head"><span class="avatar" style="background:var(--accent)">${ic('sparkles')}</span><div class="grow"><b>Path coach</b><div class="muted" style="font-size:12.5px">${A.cfg.simulateOutage ? 'Model offline (simulated outage)' : 'Simulated LLM · plug in your endpoint in js/agent.js config'}</div></div><button class="btn icon ghost" data-act="coach-close" aria-label="Close coach">${ic('x')}</button></div>
      <div class="coach-body" id="coach-body" aria-live="polite">${ui.msgs.map((m, i) => m.role === 'me' ? `<div class="msg me">${esc(m.text)}</div>` : `<div class="msg bot">${m.loading ? '<span class="dots"><i></i><i></i><i></i></span>' : md(m.text)}${m.source === 'fallback' ? `<div class="muted" style="font-size:12.5px;margin-top:8px">${ic('alert')} Offline mode — answered by simple rules. <button class="btn sm ghost" data-act="coach-retry" data-q="${esc(m.q)}">Retry with agent</button></div>` : ''}${m.actions && m.actions.length ? `<div class="actions">${m.actions.map((a) => `<button class="btn sm" data-act="coach-action" data-type="${a.type}" data-value="${esc(a.value)}">${esc(a.label)}</button>`).join('')}</div>` : ''}</div>`).join('')}
        ${ui.msgs.length < 3 ? `<div class="row wrap">${quick.map((q) => `<button class="chip" data-act="coach-q" data-q="${esc(q)}">${esc(q)}</button>`).join('')}</div>` : ''}</div>
      <div class="coach-foot"><form id="coach-form"><input type="text" id="coach-input" placeholder="Ask anything about your path…" aria-label="Message the coach" autocomplete="off"><button class="btn primary icon" aria-label="Send">${ic('right')}</button></form>
        <label class="toggle"><input type="checkbox" data-act="toggle-outage" ${A.cfg.simulateOutage ? 'checked' : ''}> Simulate LLM outage</label></div>`;
    const body = $('#coach-body'); if (body) body.scrollTop = body.scrollHeight;
  }
  async function ask(q) {
    if (ui.coachBusy || !q.trim()) return;
    ui.coachOpen = true; ui.coachBusy = true;
    ui.msgs.push({ role: 'me', text: q }); const m = { role: 'bot', loading: true, q }; ui.msgs.push(m); renderCoach();
    const r = await A.run('chat', { text: q, user: user() });
    Object.assign(m, { loading: false, text: r.data.text, actions: r.data.actions, source: r.source });
    ui.coachBusy = false; renderCoach(); const i = $('#coach-input'); i && i.focus();
  }
  function runAction(type, value) {
    const u = user();
    if (type === 'goto') { go(value); }
    else if (type === 'done') { markStep(value); }
    else if (type === 'discover') { ui.discSkill = +value; go('discover'); }
    else if (type === 'pace') { afterMutation(E.setPace(u, +value), 'Pace set'); }
    else if (type === 'remove') { afterMutation(E.removeTarget(u, +value), 'Removed'); }
    else if (type === 'add') { afterMutation(E.addTarget(u, +value, 3), 'Added'); }
    else if (type === 'useCustom') {
      const c = A.lastCustom; if (!c) return;
      const targets = {}; c.skills.forEach((x) => { targets[E.registerCustom(x.name)] = x.level; });
      ui.wiz = { ...ui.wiz, mode: 'guided', step: 3, direction: 'custom', targetId: null, ai: null, draft: { templateId: null, kind: 'custom', title: c.title, track: null, direction: 'custom', targets, pace: (u.goal && u.goal.pace) || 4, capstone: c.capstone, content: c.content } };
      ui.coachOpen = false; save(); go('goal');
    }
    else if (type === 'useGoal') { const t = role(value); ui.wiz = { ...ui.wiz, mode: 'guided', step: 3, direction: ui.wiz.direction || 'horizontal', targetId: t.id }; startDraft(t, ui.wiz.direction); ui.coachOpen = false; go('goal'); }
  }

  /* ───────── actions ───────── */
  function markStep(id) {
    const u = user(), r = E.toggleStep(u, id);
    if (!r) return;
    save();
    if (r.undone) toast('Marked as not done'); else {
      toast(r.levelUp ? `${r.levelUp.skill} reached L${r.levelUp.level} 🎉` + (r.next ? ` · next: ${r.next.skillName} — ${r.next.label}` : '') : r.finished ? 'Path complete — capstone time!' : 'Step done' + (r.next ? ` · next: ${r.next.skillName} — ${r.next.label}` : ''));
    }
    render();
  }
  const go = (v) => { if (location.hash === '#/' + v) render(); else location.hash = '#/' + v; };

  async function askAgentGoal() {
    const text = ui.wiz.text.trim();
    if (!text) { toast('Describe who you want to become first', 'info'); return; }
    ui.wiz.loading = true; ui.wiz.ai = null; render();
    ui.wiz.ai = await A.run('interpret-goal', { text, user: user() });
    ui.wiz.loading = false; render();
  }
  async function explainSkill(id) {
    ui.explain[id] = { loading: true }; render();
    const r = await A.run('explain-skill', { user: user(), skillId: id });
    ui.explain[id] = { text: r.data.text, source: r.source }; render();
  }

  document.addEventListener('click', (e) => {
    const t = e.target.closest('[data-act]'); if (!t) { if (ui.menu && !e.target.closest('.who')) { ui.menu = false; renderShell(); } return; }
    const a = t.dataset.act, u = user(), id = t.dataset.id, w = ui.wiz;
    switch (a) {
      case 'toggle-menu': ui.menu = !ui.menu; renderShell(); return;
      case 'switch-user': state.currentUserId = id; ui.menu = false; ui.explain = {}; ui.wiz = { ...ui.wiz, step: 1, direction: null, targetId: null, draft: null, ai: null }; ui.msgs = []; save(); if (t.dataset.to) go(t.dataset.to); else if (ui.view === 'team') go('overview'); else render(); toast('Switched to ' + user().name.split(' ')[0]); return;
      case 'go-team': ui.menu = false; go('team'); return;
      case 'toggle-theme': { const dark = document.documentElement.dataset.theme === 'dark' || (!document.documentElement.dataset.theme && matchMedia('(prefers-color-scheme: dark)').matches); const nt = dark ? 'light' : 'dark'; document.documentElement.dataset.theme = nt; state.theme = nt; save(); renderShell(); return; }
      case 'reset-demo': S.reset(); Object.assign(state, S.state); S.state = state; E.loadCustom(state.customSkills); ui.msgs = []; ui.explain = {}; ui.wiz.draft = null; ui.wiz.step = 1; render(); toast('Demo data restored'); return;
      /* profile */
      case 'set-level': { const lv = +t.dataset.lv, cur = E.level(u, +id); const d = E.setSkillLevel(u, +id, cur === lv ? lv - 1 : lv); afterMutation(d && (d.added.length || d.removed.length) ? d : null); if (!d) { save(); } return; }
      case 'remove-skill': { const d = E.removeSkill(u, +id); save(); d && (d.added.length || d.removed.length) ? afterMutation(d) : render(); return; }
      case 'pick-custom':
      case 'pick-skill': {
        const sid = a === 'pick-custom' ? E.registerCustom(t.dataset.name) : +id, ctx = t.dataset.ctx;
        if (ctx === 'profile') { E.addSkill(u, sid, 1); save(); render(); toast(E.name(sid) + ' added — set its level'); }
        else if (ctx === 'draft') { w.draft.targets[sid] = 3; render(); }
        else afterMutation(E.addTarget(u, sid, 3), 'Added ' + E.name(sid));
        return;
      }
      /* wizard */
      case 'wiz-mode': w.mode = t.dataset.mode; render(); return;
      case 'wiz-dir': w.direction = t.dataset.dir; w.targetId = null; w.step = 2; w.draft = null; render(); return;
      case 'wiz-target': w.targetId = id; render(); return;
      case 'wiz-next2': { const tpl = role(w.targetId); startDraft(tpl, w.direction); w.step = 3; render(); return; }
      case 'wiz-custom': startDraft(null, 'project'); w.draft.title = w.customName || 'My project'; w.step = 3; render(); return;
      case 'wiz-step': w.step = +t.dataset.step; render(); return;
      case 'draft-level': { const d = w.draft; d.targets[id] = Math.max(1, Math.min(5, d.targets[id] + +t.dataset.d)); render(); return; }
      case 'draft-remove': delete w.draft.targets[id]; render(); return;
      case 'draft-reset': { const tpl = role(w.draft.templateId); w.draft.targets = { ...tpl.skills }; render(); return; }
      case 'wiz-create': {
        const d = w.draft; E.applyGoal(u, d); u.goal.pace = d.pace; save();
        ui.wiz = { mode: 'guided', step: 1, direction: null, targetId: null, draft: null, text: '', ai: null, loading: false, customName: '' };
        toast('Goal set: ' + d.title); go('gap'); return;
      }
      case 'wiz-example': w.text = t.dataset.text; w.ai = null; render(); $('#wiz-text') && $('#wiz-text').focus(); return;
      case 'wiz-ask': askAgentGoal(); return;
      case 'wiz-use-ai': {
        const extras = [...document.querySelectorAll('[data-extra]:checked')].map((c) => ({ id: +c.dataset.extra, level: +c.dataset.lv }));
        const tpl = role(id); w.direction = t.dataset.dir; w.targetId = id; startDraft(tpl, w.direction, extras); w.step = 3; w.mode = 'guided'; render(); return;
      }
      case 'wiz-use-custom': {
        const c = w.ai.data.custom, targets = {};
        c.skills.forEach((x) => { targets[E.registerCustom(x.name)] = x.level; });
        w.draft = { templateId: null, kind: 'custom', title: c.title, track: null, direction: 'custom', targets, pace: (u.goal && u.goal.pace) || 4, capstone: c.capstone, content: c.content };
        w.mode = 'guided'; w.step = 3; save(); render(); return;
      }
      case 'toggle-outage': A.cfg.simulateOutage = t.checked; toast(t.checked ? 'LLM outage simulated — fallback mode on' : 'Agent back online', t.checked ? 'alert' : 'check'); render(); renderCoach(); return;
      /* gap */
      case 'gap-filter': ui.gapFilter = t.dataset.f; render(); return;
      case 'gap-step': { const nl = u.goal.targets[id] + +t.dataset.d; if (nl < 1 || nl > 5) return; afterMutation(E.setTarget(u, +id, nl), 'Target changed'); return; }
      case 'gap-remove': afterMutation(E.removeTarget(u, +id), 'Removed ' + E.name(id)); return;
      case 'gap-reset': afterMutation(E.resetTargets(u), 'Reset'); return;
      case 'gap-explain': explainSkill(+id); return;
      /* path & progress */
      case 'toggle-step': markStep(id); return;
      case 'dismiss-change': ui.dismissed = +t.dataset.at; render(); return;
      case 'find-resources': ui.discSkill = +id; go('discover'); return;
      case 'wi-action': ui.whatif = { action: t.dataset.a, skillId: '', pace: '' }; render(); return;
      case 'wi-apply': {
        const x = ui.whatif; let d;
        if (x.action === 'remove') d = E.removeTarget(u, +x.skillId); else if (x.action === 'add') d = E.addTarget(u, +x.skillId, 3); else d = E.setPace(u, +x.pace);
        ui.whatif = { action: x.action, skillId: '', pace: '' }; afterMutation(d, 'Applied'); return;
      }
      /* discover */
      case 'disc-skill': ui.discSkill = id ? +id : null; render(); return;
      case 'mood': ui.mood = t.dataset.m; ui.playlist = null; render(); return;
      case 'playlist': ui.playlist = id; render(); return;
      /* team */
      case 'add-user': userModal(null); return;
      case 'edit-user': userModal(id); return;
      case 'delete-user': confirmDelete(id); return;
      case 'confirm-delete': { state.users = state.users.filter((x) => x.id !== id); if (state.currentUserId === id) state.currentUserId = state.users[0].id; save(); $('#modal').innerHTML = ''; render(); toast('Person removed'); return; }
      case 'close-modal': $('#modal').innerHTML = ''; return;
      case 'close-modal-bg': if (e.target === t) $('#modal').innerHTML = ''; return;
      /* coach */
      case 'coach-open': ui.coachOpen = true; renderCoach(); setTimeout(() => { const i = $('#coach-input'); i && i.focus(); }, 260); return;
      case 'coach-close': ui.coachOpen = false; renderCoach(); return;
      case 'coach-q': ask(t.dataset.q); return;
      case 'coach-retry': { const q = t.dataset.q; ui.msgs = ui.msgs.slice(0, -2); ask(q); return; }
      case 'coach-action': runAction(t.dataset.type, t.dataset.value); return;
    }
  });
  document.addEventListener('change', (e) => {
    const t = e.target, u = user(), f = t.dataset && t.dataset.field;
    if (t.dataset && t.dataset.years) { E.setSkill(u, +t.dataset.years, { years: Math.max(0, +t.value || 0) }); save(); return; }
    if (!f) return;
    if (f === 'name') { u.name = t.value.trim() || u.name; save(); renderShell(); }
    else if (f === 'roleId') { u.roleId = t.value || null; save(); renderShell(); }
    else if (f === 'years') { u.years = Math.max(0, +t.value || 0); save(); }
    else if (f === 'pace') { afterMutation(E.setPace(u, +t.value), 'Pace changed'); }
    else if (f === 'wi-skill') { ui.whatif.skillId = t.value; render(); }
    else if (f === 'wi-pace') { ui.whatif.pace = t.value; render(); }
  });
  document.addEventListener('input', (e) => {
    const t = e.target;
    if (t.dataset.skillSearch) fillResults(t);
    else if (t.dataset.field === 'wiz-text') ui.wiz.text = t.value;
    else if (t.dataset.field === 'custom-name') ui.wiz.customName = t.value;
    else if (t.dataset.field === 'draft-pace') { ui.wiz.draft.pace = +t.value; const o = $('#pace-out'); if (o) o.textContent = t.value; }
  });
  document.addEventListener('change', (e) => { if (e.target.dataset && e.target.dataset.field === 'draft-pace') render(); });
  document.addEventListener('focusin', (e) => { if (e.target.dataset && e.target.dataset.skillSearch) fillResults(e.target); });
  document.addEventListener('submit', (e) => {
    if (e.target.id === 'coach-form') { e.preventDefault(); const i = $('#coach-input'); const q = i.value; i.value = ''; ask(q); }
    else if (e.target.id === 'user-form') {
      e.preventDefault();
      const fd = new FormData(e.target), id = e.target.dataset.id;
      if (id) { const x = state.users.find((y) => y.id === id); x.name = fd.get('name').trim(); x.roleId = fd.get('roleId') || null; x.years = +fd.get('years') || 0; toast('Saved'); }
      else { const n = E.newUser({ name: fd.get('name').trim(), roleId: fd.get('roleId'), years: fd.get('years'), seedSkills: !!fd.get('seed') }); state.users.push(n); toast(n.name + ' added — set a goal for them'); }
      save(); $('#modal').innerHTML = ''; render();
    }
  });
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    if ($('#modal').innerHTML) $('#modal').innerHTML = ''; else if (ui.coachOpen) { ui.coachOpen = false; renderCoach(); } else if (ui.menu) { ui.menu = false; renderShell(); }
  });

  /* ───────── routing & render ───────── */
  const VIEWS = { overview: vOverview, profile: vProfile, goal: vGoal, gap: vGap, path: vPath, progress: vProgress, team: vTeam };
  function render() {
    const y = window.scrollY, u = user(), v = VIEWS[ui.view] || vOverview;
    renderShell();
    $('#view').innerHTML = v(u);
    window.scrollTo(0, y);
    document.title = 'Waypoint · ' + (NAV.find((n) => n[0] === ui.view) || [, 'Overview'])[1];
  }
  function route() {
    const v = (location.hash.replace(/^#\/?/, '') || 'overview').split('?')[0];
    ui.view = VIEWS[v] ? v : 'overview'; ui.menu = false;   // #/discover now lives inside the overview
    render(); window.scrollTo(0, 0);
    if (v === 'discover') { const el = $('#discover'); if (el) el.scrollIntoView(); }
  }
  window.addEventListener('hashchange', route);
  if (state.theme) document.documentElement.dataset.theme = state.theme;
  route(); renderCoach();
  window.WPApp = { render, ui, state };
})();
