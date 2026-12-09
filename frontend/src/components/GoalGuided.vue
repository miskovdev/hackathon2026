<script setup>
import { ref, computed, watch, onMounted } from 'vue'
import { useRouter } from 'vue-router'
import { api } from '../api'
import { useApp } from '../stores/app'
import Icon from './Icon.vue'
import Ring from './Ring.vue'
import LvBar from './LvBar.vue'
import SkillPicker from './SkillPicker.vue'

const app = useApp()
const router = useRouter()
const w = computed(() => app.wiz)
const cur = computed(() => app.role(app.user.roleId))
const STEPS = ['Direction', 'Target', 'Tune skills', 'Review']
const DIRS = [['vertical', 'Move up', 'Go deeper in your own track: senior, architect, tech lead.'], ['horizontal', 'Move across', 'Switch to an adjacent track and reuse what transfers.'], ['newstack', 'Learn a new stack', 'Pick up a language or framework you haven’t used.'], ['project', 'Prepare a project', 'Get exactly the skills a specific project needs.']]

/* step 2: targets from the API */
const options = ref([])
const optLoading = ref(false)
async function loadOptions() {
  if (!w.value.direction || w.value.direction === 'custom') return
  optLoading.value = true
  try { options.value = await api.get(`/users/${app.user.id}/goal-options?direction=${w.value.direction}`) } catch (e) { app.fail(e) } finally { optLoading.value = false }
}
watch(() => [w.value.step, w.value.direction], () => { if (w.value.step === 2) loadOptions() }, { immediate: true })
const ladder = computed(() => (w.value.direction === 'vertical' && cur.value ? app.goals.filter((g) => g.kind === 'role' && g.track === cur.value.track).sort((a, b) => b.rank - a.rank) : null))

function dir(d) { w.value.direction = d; w.value.targetId = null; w.value.step = 2; w.value.draft = null }
function toTune() { app.startDraft(app.role(w.value.targetId), w.value.direction); w.value.step = 3 }
function startProject() { app.startDraft(null, 'project'); w.value.draft.title = w.value.customName || 'My project'; w.value.step = 3 }

/* step 3/4: live estimate from the API (debounced) */
const draft = computed(() => w.value.draft)
const est = ref(null)
let timer, seq = 0
function estimate() {
  clearTimeout(timer)
  if (!draft.value || !Object.keys(draft.value.targets).length) { est.value = null; return }
  timer = setTimeout(async () => {
    const my = ++seq
    try { const r = await api.post(`/users/${app.user.id}/goal/preview`, { targets: draft.value.targets, pace: draft.value.pace }); if (my === seq) est.value = r } catch (e) { if (my === seq) est.value = null }
  }, 200)
}
watch(() => (draft.value ? JSON.stringify([draft.value.targets, draft.value.pace]) : ''), estimate, { immediate: true })
const ents = computed(() => (draft.value ? Object.entries(draft.value.targets).map(([id, n]) => ({ id: +id, n, have: app.level(id) })).sort((a, b) => (b.n - b.have) - (a.n - a.have)) : []))
const bump = (id, dlt) => { draft.value.targets[id] = Math.max(1, Math.min(5, draft.value.targets[id] + dlt)) }
const drop = (id) => { delete draft.value.targets[id] }
const addSkill = (s) => { draft.value.targets[s.id] = 3 }
const resetTpl = () => { draft.value.targets = { ...app.role(draft.value.templateId).skills } }

async function create() {
  const d = draft.value
  try {
    const r = await api.put(`/users/${app.user.id}/goal`, { kind: d.kind, templateId: d.templateId, title: d.title, direction: d.direction, track: d.track, targets: d.targets, pace: d.pace, capstone: d.capstone || null, theme: d.theme || null, content: d.content || null })
    app.user = r.user; app.refreshUsers(); app.resetWiz(); app.discSkill = null
    app.toast('Goal set: ' + d.title); router.push('/gap')
  } catch (e) { app.fail(e) }
}
</script>

<template>
  <div class="stepper" role="list"><button v-for="(s, i) in STEPS" :key="s" role="listitem" type="button" :class="w.step === i + 1 ? 'cur' : w.step > i + 1 ? 'done' : ''" :disabled="i + 1 > w.step && !w.draft" @click="w.step = i + 1"><span class="n"><Icon v-if="w.step > i + 1" name="check" /><template v-else>{{ i + 1 }}</template></span>{{ s }}</button></div>

  <!-- 1 · direction -->
  <div v-if="w.step === 1">
    <div class="card soft row wrap" style="margin-bottom:16px"><Icon name="pin" /><span>You are here: <b>{{ cur ? cur.title : 'role not set' }}</b><template v-if="app.user.years"> · {{ app.user.years }} yrs</template></span><router-link class="btn sm ghost" to="/profile">Edit</router-link></div>
    <div class="grid g4"><button v-for="[d, t, s] in DIRS" :key="d" class="dir-card" type="button" :aria-pressed="w.direction === d" @click="dir(d)"><span class="big"><Icon :name="app.dir(d).icon" /></span><h3>{{ t }}</h3><span class="muted" style="font-size:13.5px">{{ s }}</span></button></div>
  </div>

  <!-- 2 · target -->
  <template v-else-if="w.step === 2">
    <div class="grid" :style="{ gridTemplateColumns: (ladder ? '260px ' : '') + 'minmax(0,1fr)', alignItems: 'start' }" id="target-grid">
      <div v-if="ladder" class="card"><h3 style="margin-bottom:10px">Your ladder · {{ app.config.tracks[cur.track].label }}</h3><div class="ladder">
        <div v-for="g in ladder" :key="g.id" class="rung" :class="g.id === cur.id ? 'here' : g.rank > cur.rank ? 'up' : ''"><Icon v-if="g.id === cur.id" name="pin" /><Icon v-else-if="g.rank > cur.rank" name="up" />{{ g.title }}</div>
        <div class="rung up"><Icon name="users" /> Management: Tech Lead / EM</div></div></div>
      <div class="stack">
        <div v-if="optLoading" class="card flat row"><span class="spin"></span><span>Matching goals against your skills…</span></div>
        <button v-for="o in options" :key="o.goal.id" class="target" type="button" :aria-pressed="w.targetId === o.goal.id" @click="w.targetId = o.goal.id">
          <Ring :pct="o.fit" :size="58" :stroke="7" color="var(--ok)" track="var(--line)" />
          <span><b style="font-family:var(--f-display);font-size:17px">{{ o.goal.title }}</b> <span v-if="o.goal.kind === 'role'" class="chip">{{ app.config.tracks[o.goal.track].label }}</span><span v-else class="chip accent">{{ o.goal.kind }}</span><br>
            <span class="muted" style="font-size:13.5px">{{ o.goal.blurb }}</span><template v-if="o.transfers.length"><br><span style="font-size:12.5px" class="muted">Transfers: {{ o.transfers.join(', ') }}</span></template></span>
          <span style="text-align:right"><b>~{{ o.hours }} h</b><br><span class="muted" style="font-size:12.5px">{{ Object.keys(o.goal.skills).length }} skills</span></span></button>
        <div v-if="!optLoading && !options.length" class="card empty">No matching targets from your current role. Try another direction.</div>
        <div v-if="w.direction === 'project'" class="card flat"><h3 style="margin-bottom:8px">Or define your own project</h3><div class="row"><input v-model="w.customName" type="text" placeholder="Project name" aria-label="Custom project name"><button class="btn" type="button" @click="startProject">Start from scratch</button></div></div>
      </div></div>
    <div class="row" style="margin-top:18px"><button class="btn" type="button" @click="w.step = 1">Back</button><button class="btn primary" type="button" :disabled="!w.targetId" @click="toTune">Tune skills <Icon name="right" /></button></div>
  </template>

  <!-- 3 · tune -->
  <template v-else-if="w.step === 3 && draft">
    <div class="grid" style="grid-template-columns:minmax(0,1fr) 300px;align-items:start" id="tune-grid">
      <div class="card"><div class="card-head"><div><h2>{{ draft.title }}</h2><span class="muted" style="font-size:13.5px">Add or remove skills and adjust the level you want to reach.</span></div></div>
        <div style="margin-bottom:14px"><SkillPicker :exclude="Object.keys(draft.targets)" placeholder="Add a skill to this goal…" @pick="addSkill" /></div>
        <div v-for="x in ents" :key="x.id" class="gap-row" style="grid-template-columns:minmax(120px,1fr) minmax(100px,1fr) auto auto">
          <div><b>{{ app.name(x.id) }}</b><div class="skill-crumb">you: L{{ x.have }} · {{ app.lv(x.have) }}</div></div><LvBar :have="x.have" :need="x.n" />
          <div class="stepper-num"><button type="button" :aria-label="`Lower target for ${app.name(x.id)}`" @click="bump(x.id, -1)">−</button><span>L{{ x.n }} {{ app.lv(x.n) }}</span><button type="button" :aria-label="`Raise target for ${app.name(x.id)}`" @click="bump(x.id, 1)">+</button></div>
          <button class="btn icon ghost danger" type="button" :aria-label="`Remove ${app.name(x.id)}`" @click="drop(x.id)"><Icon name="x" /></button></div>
        <div v-if="!ents.length" class="empty"><p>No skills yet — search above to add some.</p></div>
        <div v-if="draft.templateId" style="margin-top:12px"><button class="btn sm ghost" type="button" @click="resetTpl"><Icon name="refresh" /> Reset to template</button></div></div>
      <div class="card sticky" style="top:90px"><h3>Live estimate</h3>
        <div class="summary" style="margin:12px 0"><div class="stat"><b>{{ est ? est.gaps.toBuild : '–' }}</b><span>gaps</span></div><div class="stat"><b>{{ est ? est.hours + ' h' : '–' }}</b><span>total</span></div><div class="stat"><b>{{ est ? est.weeks + ' wk' : '–' }}</b><span>at pace</span></div></div>
        <label class="field">Hours per week: <b style="color:var(--ink)">{{ draft.pace }}</b><input v-model.number="draft.pace" type="range" min="1" max="20"></label>
        <button class="btn primary" style="width:100%;margin-top:14px;justify-content:center" type="button" :disabled="!ents.length" @click="w.step = 4">Review <Icon name="right" /></button></div></div>
    <div class="row" style="margin-top:18px"><button class="btn" type="button" @click="w.step = 2">Back</button></div>
  </template>

  <!-- 4 · review -->
  <template v-else-if="w.step === 4 && draft">
    <div class="card"><div class="row spread wrap"><div><div class="eyebrow">Review</div><h2>{{ draft.title }}</h2><span class="chip brand" style="margin-top:6px"><Icon :name="app.dir(draft.direction).icon" /> {{ app.dir(draft.direction).label }}</span></div>
      <Ring v-if="est" :pct="est.fit" :size="84" :stroke="9" color="var(--ok)" track="var(--line)" /></div><hr>
      <div v-if="est" class="grid g4"><div class="tile"><b>{{ est.gaps.toBuild }}</b><span>skills to build</span></div><div class="tile"><b>{{ est.gaps.met }}</b><span>already met</span></div><div class="tile"><b>{{ est.steps }}</b><span>path steps</span></div><div class="tile"><b>{{ est.weeks }} wk</b><span>{{ draft.pace }} h/week</span></div></div>
      <p v-if="est" class="muted" style="margin:14px 0 4px">Your path will have {{ est.phases.map((n, i) => n ? `${n} steps in phase ${i + 1}` : '').filter(Boolean).join(', ') }} and a capstone.</p>
      <div class="row wrap" style="margin-top:16px"><button class="btn primary" type="button" @click="create"><Icon name="check" /> Create my path</button><button class="btn" type="button" @click="w.step = 3">Back to tune</button></div></div>
  </template>
</template>
