import { defineStore } from 'pinia'
import { api } from '../api'
import router from '../router'
import { first } from '../lib/helpers'

const freshWiz = () => ({ mode: 'guided', step: 1, direction: null, targetId: null, draft: null, text: '', ai: null, loading: false, customName: '' })
const store = (k, v) => { try { v == null ? localStorage.removeItem(k) : localStorage.setItem(k, v) } catch (e) { /* storage is only a convenience */ } }
const stored = (k) => { try { return localStorage.getItem(k) } catch (e) { return null } }

export const useApp = defineStore('app', {
  state: () => ({
    ready: false, bootError: null,
    skills: [], goals: [], config: { tracks: {}, levels: [], moods: {}, phases: {}, directions: {} }, ai: { configured: false },
    users: [], user: null,
    toasts: [], theme: stored('waypoint.theme'), menu: false, modal: null,
    coachOpen: false, coachBusy: false, msgs: [], simulateOutage: false,
    wiz: freshWiz(), discSkill: null, dismissedChange: null
  }),
  getters: {
    skillMap: (s) => new Map(s.skills.map((x) => [x.id, x])),
    roles: (s) => s.goals.filter((g) => g.kind === 'role'),
    levels: (s) => s.config.levels
  },
  actions: {
    /* ───────── boot ───────── */
    async init() {
      try {
        const [boot, users] = await Promise.all([api.get('/bootstrap'), api.get('/users')])
        this.skills = boot.skills; this.goals = boot.goals; this.config = boot.config; this.ai = boot.ai; this.users = users
        const want = stored('waypoint.user')
        const id = users.find((u) => u.id === want) ? want : users[0] && users[0].id
        if (id) await this.selectUser(id)
        this.ready = true
      } catch (e) { this.bootError = e.message }
    },
    async selectUser(id) {
      this.user = await api.get('/users/' + id)
      store('waypoint.user', id)
    },
    async switchUser(id) {
      this.menu = false
      await this.selectUser(id)
      this.msgs = []; this.wiz = freshWiz(); this.discSkill = null
      this.toast('Switched to ' + first(this.user.name))
    },
    async refreshUsers() { this.users = await api.get('/users') },
    async resetDemo() {
      await api.post('/admin/reset')
      const [boot, users] = await Promise.all([api.get('/bootstrap'), api.get('/users')])
      this.skills = boot.skills; this.users = users
      await this.selectUser(users[0].id)
      this.msgs = []; this.wiz = freshWiz()
      this.toast('Demo data restored')
    },

    /* ───────── lookups ───────── */
    name(id) { const s = this.skillMap.get(+id); return s ? s.name : '#' + id },
    chain(id) { const out = []; let s = this.skillMap.get(+id); while (s && out.length < 20) { out.unshift(s); s = s.parentId ? this.skillMap.get(s.parentId) : null } return out },
    root(id) { return this.chain(id)[0] },
    isCustom(id) { return +id >= 90000 },
    role(id) { return this.goals.find((g) => g.id === id) },
    level(id) { const s = this.user && this.user.skills.find((x) => x.id === +id); return s ? s.level : 0 },
    lv(n) { return this.config.levels[n] || '' },
    dir(d) { return this.config.directions[d] || this.config.directions.custom || { label: d, icon: 'target' } },
    addSkillLocal(s) { if (!this.skillMap.has(s.id)) this.skills = [...this.skills, s] },
    async createCustomSkill(name) { const s = await api.post('/skills/custom', { name }); this.addSkillLocal(s); return s },

    /* ───────── feedback ───────── */
    toast(msg, icon = 'check') {
      const t = { id: Math.random().toString(36).slice(2), msg, icon }
      this.toasts.push(t)
      setTimeout(() => { this.toasts = this.toasts.filter((x) => x.id !== t.id) }, 4200)
    },
    fail(e) { this.toast(e.message || String(e), 'alert') },
    /** Run an API call that returns {user, diff}; adopt the new user and announce what changed in the path. */
    async mutate(promise, prefix = 'Path updated') {
      try {
        const r = await promise
        this.user = r.user
        this.refreshUsers()
        const d = r.diff
        if (d && (d.added.length || d.removed.length || d.hoursDelta || d.weeksDelta)) this.toast(prefix + ': ' + d.summary, 'refresh')
        return r
      } catch (e) { this.fail(e); return null }
    },
    toggleTheme() {
      const cur = document.documentElement.dataset.theme
      const dark = cur === 'dark' || (!cur && matchMedia('(prefers-color-scheme: dark)').matches)
      this.theme = dark ? 'light' : 'dark'
      document.documentElement.dataset.theme = this.theme
      store('waypoint.theme', this.theme)
    },

    /* ───────── progress ───────── */
    async toggleStep(stepId) {
      try {
        const { result: r, user } = await api.post(`/users/${this.user.id}/steps/${encodeURIComponent(stepId)}/toggle`)
        this.user = user; this.refreshUsers()
        if (r.undone) this.toast('Marked as not done')
        else {
          const next = r.next ? ` · next: ${r.next.skillName} — ${r.next.label || ''}`.replace(/ — $/, '') : ''
          this.toast(r.levelUp ? `${r.levelUp.skill} reached L${r.levelUp.level} 🎉` + next : r.finished ? 'Path complete — capstone time!' : 'Step done' + next)
        }
      } catch (e) { this.fail(e) }
    },

    /* ───────── goal wizard state (shared with the coach) ───────── */
    resetWiz() { this.wiz = freshWiz() },
    startDraft(tpl, direction, extras = []) {
      const targets = tpl ? { ...tpl.skills } : {}
      extras.forEach((x) => { targets[x.id] = x.level })
      this.wiz.draft = {
        templateId: tpl ? tpl.id : null, kind: tpl ? tpl.kind : 'project', title: tpl ? tpl.title : this.wiz.customName || 'My project',
        track: tpl ? tpl.track : null, direction: direction || 'custom', targets, pace: (this.user.goal && this.user.goal.pace) || 6
      }
    },
    /** Agent proposed an off-graph career: register its skills and open the "tune" step. */
    async startCustomDraft(plan) {
      const targets = {}
      for (const x of plan.skills) { const s = await this.createCustomSkill(x.name); targets[s.id] = x.level }
      this.wiz = {
        ...freshWiz(), mode: 'guided', step: 3, direction: 'custom',
        draft: { templateId: null, kind: 'custom', title: plan.title, track: null, direction: 'custom', targets, pace: (this.user.goal && this.user.goal.pace) || 4, capstone: plan.capstone, theme: plan.theme, content: plan.content }
      }
      this.coachOpen = false
      router.push('/goal')
    },

    /* ───────── coach ───────── */
    async ask(q) {
      q = (q || '').trim()
      if (this.coachBusy || !q) return
      this.coachOpen = true; this.coachBusy = true
      this.msgs.push({ role: 'me', text: q })
      const m = { role: 'bot', loading: true, q, text: '' }
      this.msgs.push(m)
      const mine = this.msgs[this.msgs.length - 1]
      try {
        const r = await api.post('/agent/chat', { userId: this.user.id, text: q, simulateOutage: this.simulateOutage })
        Object.assign(mine, { loading: false, text: r.data.text, actions: r.data.actions, payload: r.data.payload, source: r.source, error: r.error })
      } catch (e) {
        Object.assign(mine, { loading: false, text: 'I couldn’t reach the server just now. ' + e.message, actions: [], source: 'fallback', error: e.message })
      }
      this.coachBusy = false
    },
    retryAsk(q) { this.msgs = this.msgs.slice(0, -2); return this.ask(q) },
    async runAction(a, payload) {
      const id = this.user.id
      switch (a.type) {
        case 'goto': router.push('/' + a.value); break
        case 'done': await this.toggleStep(a.value); break
        case 'discover': this.discSkill = +a.value; this.coachOpen = false; router.push('/overview#discover'); break
        case 'pace': await this.mutate(api.put(`/users/${id}/goal/pace`, { pace: +a.value }), 'Pace set'); break
        case 'remove': await this.mutate(api.del(`/users/${id}/goal/targets/${a.value}`), 'Removed'); break
        case 'add': await this.mutate(api.put(`/users/${id}/goal/targets/${a.value}`, { level: 3 }), 'Added'); break
        case 'useCustom': if (payload) { try { await this.startCustomDraft(payload) } catch (e) { this.fail(e) } } break
        case 'useGoal': {
          const t = this.role(a.value)
          this.wiz = { ...freshWiz(), mode: 'guided', step: 3, direction: this.wiz.direction || 'horizontal', targetId: t.id }
          this.startDraft(t, this.wiz.direction)
          this.coachOpen = false; router.push('/goal'); break
        }
      }
    }
  }
})
