<script setup>
import { ref, reactive, watch, computed } from 'vue'
import { api } from '../api'
import { useApp } from '../stores/app'
import { useUserData } from '../composables'
import { fmtDate, ago, signed } from '../lib/helpers'
import Icon from '../components/Icon.vue'
import Ring from '../components/Ring.vue'
import LvBar from '../components/LvBar.vue'
import NeedsGoal from '../components/NeedsGoal.vue'

const app = useApp()
const { data: plan } = useUserData((id) => (app.user.goal ? api.get(`/users/${id}/plan`) : null))
const { data: gapData } = useUserData((id) => (app.user.goal ? api.get(`/users/${id}/gaps`) : null))
const { data: weekly } = useUserData((id) => api.get(`/users/${id}/weekly-hours`))

const wi = reactive({ action: 'remove', skillId: '', pace: '' })
const pv = ref(null)
const pvError = ref(null)
let seq = 0
async function preview() {
  const my = ++seq
  pv.value = null; pvError.value = null
  const body = { action: wi.action, skillId: wi.skillId ? +wi.skillId : undefined, pace: wi.pace ? +wi.pace : undefined }
  if ((wi.action === 'pace' && !wi.pace) || (wi.action !== 'pace' && !wi.skillId)) return
  try { const r = await api.post(`/users/${app.user.id}/whatif`, body); if (my === seq) pv.value = r.diff } catch (e) { if (my === seq) pvError.value = e.message }
}
watch(() => [wi.action, wi.skillId, wi.pace], preview)
watch(() => app.user, () => { wi.skillId = ''; wi.pace = ''; pv.value = null })
const pick = (a) => { wi.action = a; wi.skillId = ''; wi.pace = '' }
async function apply() {
  const r = await app.mutate(api.post(`/users/${app.user.id}/whatif/apply`, { action: wi.action, skillId: wi.skillId ? +wi.skillId : undefined, pace: wi.pace ? +wi.pace : undefined }), 'Applied')
  if (r) { wi.skillId = ''; wi.pace = '' }
}
const targets = computed(() => (app.user.goal ? Object.keys(app.user.goal.targets).map(Number).map((id) => app.skillMap.get(id)).filter(Boolean).sort((a, b) => a.name.localeCompare(b.name)) : []))
const addable = computed(() => (app.user.goal ? app.skills.filter((s) => !app.user.goal.targets[s.id]).sort((a, b) => a.name.localeCompare(b.name)) : []))
const recent = computed(() => Object.entries(app.user.done).sort((a, b) => b[1].at - a[1].at).slice(0, 5))
const next = computed(() => plan.value && plan.value.steps.find((s) => s.id === plan.value.nextId))
const after = computed(() => (plan.value ? plan.value.steps.filter((s) => s.todo).slice(1, 3) : []))
const maxH = computed(() => Math.max(1, ...(weekly.value ? weekly.value.weeks : [0])))
const list = (a, n = 4) => a.slice(0, n).map((s) => s.skillName + ' L' + s.level).join(', ') + (a.length > n ? '…' : '')
</script>

<template>
  <NeedsGoal v-if="!app.user.goal" title="Progress is measured against your path." />
  <div v-else-if="plan && gapData && weekly">
    <div class="page-head"><div><div class="eyebrow">Step 5 · Progress check</div><h1>{{ plan.pct }}% of the way to {{ app.user.goal.title }}</h1><p>See what’s done, what’s next and what would change if you adjust the plan.</p></div></div>
    <div class="grid g3" style="margin-bottom:16px">
      <div class="card"><div class="row"><Ring :pct="plan.pct" :size="92" :stroke="10" color="var(--accent)" track="var(--line)" /><div><b style="font-size:18px">{{ plan.doneCount }} of {{ plan.doneCount + plan.todoCount }} steps</b><div class="muted">{{ plan.doneHours }} h done · {{ plan.remaining }} h left</div><div class="muted">ETA {{ fmtDate(plan.eta) }} ({{ plan.weeks }} wk)</div></div></div></div>
      <div class="card" style="grid-column:span 2"><div class="card-head"><h3>Hours per week</h3><span class="muted" style="font-size:13px">target {{ plan.pace }} h</span></div>
        <div class="bars" role="img" aria-label="Hours completed in the last six weeks"><div v-for="(h, i) in weekly.weeks" :key="i"><i :style="{ height: Math.max(3, (h / maxH) * 80) + 'px' }" :title="h + ' h'"></i>{{ h ? h + 'h' : '' }}<span>{{ i === weekly.weeks.length - 1 ? 'now' : '−' + (weekly.weeks.length - 1 - i) + 'w' }}</span></div></div></div></div>
    <div class="grid g2" style="margin-bottom:16px">
      <div class="card"><div class="card-head"><h2>What’s next</h2></div>
        <template v-if="next"><div class="mini" style="border-color:var(--accent)"><button class="check" type="button" aria-label="Mark done" @click="app.toggleStep(next.id)"><Icon name="check" /></button><div class="grow"><span class="chip accent">Up next</span><br><b>{{ next.skillName }} — {{ next.label }}</b><div class="muted" style="font-size:13px">{{ next.desc }}</div></div><span class="chip">{{ next.hours }} h</span></div>
          <template v-if="after.length"><div class="muted" style="margin:12px 0 6px;font-size:13px">Then</div><div v-for="s in after" :key="s.id" class="mini" style="margin-bottom:8px"><Icon name="lock" /><div class="grow">{{ s.skillName }} — {{ s.label }}</div><span class="muted">{{ s.hours }} h</span></div></template></template>
        <div v-else class="empty"><h3>All steps complete 🎉</h3><p>Pick your next goal or present your capstone.</p></div></div>
      <div class="card"><div class="card-head"><h2>Skills vs. target</h2></div><div class="stack"><div v-for="g in gapData.gaps.slice(0, 6)" :key="g.id"><div class="row spread" style="margin-bottom:5px"><b>{{ g.name }}</b><span class="muted" style="font-size:13px">L{{ g.have }} / L{{ g.need }}{{ g.delta === 0 ? ' ✓' : '' }}</span></div><LvBar :have="g.have" :need="g.need" /></div></div></div></div>

    <div class="card" style="margin-bottom:16px"><div class="card-head"><div><h2>What happens if the path changes?</h2><span class="muted" style="font-size:13.5px">Preview first. Finished steps are always kept; only remaining work moves.</span></div></div>
      <div class="row wrap" style="gap:12px;align-items:flex-end">
        <div class="seg" role="group" aria-label="Change type"><button v-for="[k, l] in [['remove', 'Drop a skill'], ['add', 'Add a skill'], ['pace', 'Change pace']]" :key="k" type="button" :aria-pressed="wi.action === k" @click="pick(k)">{{ l }}</button></div>
        <label v-if="wi.action === 'pace'" class="field" style="min-width:180px">Hours / week<select v-model="wi.pace"><option value="">Choose…</option><option v-for="h in [2, 4, 6, 8, 10, 12, 15, 20]" :key="h" :value="h">{{ h }}</option></select></label>
        <label v-else class="field" style="min-width:220px">{{ wi.action === 'remove' ? 'Skill to drop' : 'Skill to add' }}<select v-model="wi.skillId"><option value="">Choose…</option><option v-for="s in (wi.action === 'remove' ? targets : addable)" :key="s.id" :value="s.id">{{ s.name }}</option></select></label></div>
      <div v-if="pvError" class="agent-note" style="margin-top:12px"><Icon name="alert" /><span>{{ pvError }}</span></div>
      <div v-if="pv" class="card soft diff" style="margin-top:14px"><b>Preview</b>
        <span v-if="pv.added.length" class="plus">+ {{ pv.added.length }} steps: {{ list(pv.added) }}</span>
        <span v-if="pv.removed.length" class="minus">− {{ pv.removed.length }} steps: {{ list(pv.removed) }}</span>
        <span>Remaining work: <b>{{ signed(pv.hoursDelta) }} h</b> · ETA <b>{{ signed(pv.weeksDelta) }} wk</b></span><span class="muted">{{ pv.keptDone }} finished steps stay in your history.</span>
        <div><button class="btn primary sm" type="button" @click="apply"><Icon name="check" /> Apply this change</button></div></div></div>

    <div class="grid g2"><div class="card"><div class="card-head"><h2>Recent wins</h2></div>
        <ul v-if="recent.length" class="log"><li v-for="[id, d] in recent" :key="id"><span class="muted">{{ ago(d.at) }}</span><span><Icon name="check" /> {{ d.label }} <span class="muted">· {{ d.hours }} h</span></span></li></ul><p v-else class="muted">No steps finished yet.</p></div>
      <div class="card"><div class="card-head"><h2>Path change log</h2></div>
        <ul v-if="app.user.changes.length" class="log"><li v-for="c in app.user.changes.slice(0, 5)" :key="c.at + c.label"><span class="muted">{{ ago(c.at) }}</span><span><b>{{ c.label }}</b><br><span class="muted">{{ c.summary }}</span></span></li></ul><p v-else class="muted">No changes yet.</p></div></div>
  </div>
</template>
