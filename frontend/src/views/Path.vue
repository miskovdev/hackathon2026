<script setup>
import { computed, ref } from 'vue'
import { api } from '../api'
import { useApp } from '../stores/app'
import { useUserData } from '../composables'
import { useRouter } from 'vue-router'
import { fmtDate } from '../lib/helpers'
import Icon from '../components/Icon.vue'
import Ring from '../components/Ring.vue'
import NeedsGoal from '../components/NeedsGoal.vue'

const app = useApp()
const router = useRouter()
const { data: plan, error } = useUserData((id) => (app.user.goal ? api.get(`/users/${id}/plan`) : null))
const phases = computed(() => {
  if (!plan.value) return []
  return [1, 2, 3].map((n) => {
    const steps = plan.value.steps.filter((s) => s.phase === n)
    const groups = []
    steps.forEach((s) => { let g = groups.find((x) => x.id === s.skillId); if (!g) groups.push((g = { id: s.skillId, name: s.skillName, steps: [] })); g.steps.push(s) })
    return { n, steps, groups, done: steps.filter((s) => !s.todo).length, info: app.config.phases[n] }
  }).filter((p) => p.steps.length)
})
const cap = computed(() => plan.value && plan.value.steps.find((s) => s.id === 'cap'))
const last = computed(() => (app.user.changes || [])[0])
const showChange = computed(() => last.value && app.dismissedChange !== last.value.at && !last.value.label.startsWith('Goal set') && Date.now() - last.value.at < 864e5 * 3)
const range = (g) => { const l = g.steps.map((s) => s.level); return `L${Math.min(...l) - 1} → L${Math.max(...l)}` }
function findResources(id) { app.discSkill = id; router.push("/overview#discover") }
const setPace = (e) => app.mutate(api.put(`/users/${app.user.id}/goal/pace`, { pace: +e.target.value }), 'Pace changed')
</script>

<template>
  <NeedsGoal v-if="!app.user.goal" title="The path is generated from your gap." />
  <div v-else-if="error" class="agent-note"><Icon name="alert" /><span>{{ error }}</span></div>
  <div v-else-if="plan">
    <div class="page-head"><div><div class="eyebrow">Step 4 · Learning path</div><h1>Your path to {{ app.user.goal.title }}</h1><p>Steps are ordered so fundamentals come first and each skill levels up in sequence. Tick a step when it’s done — your profile levels update.</p></div>
      <div class="row wrap"><button class="btn" type="button" @click="app.ask('I only have 4 hours a week')"><Icon name="sparkles" /> Re-plan with agent</button></div></div>
    <div v-if="showChange" class="banner" role="status"><Icon name="refresh" /><div class="grow"><b>Path updated · {{ last.label }}</b><br><span class="muted">{{ last.summary }}. Your {{ plan.doneCount }} finished steps were kept.</span></div><button class="btn sm ghost" type="button" @click="app.dismissedChange = last.at">Dismiss</button></div>
    <div class="card"><div class="summary"><Ring :pct="plan.pct" :size="72" :stroke="8" color="var(--accent)" track="var(--line)" /><div class="stat"><b>{{ plan.todoCount }}</b><span>steps left</span></div><div class="stat"><b>{{ plan.remaining }} h</b><span>remaining</span></div><div class="stat"><b>{{ plan.weeks }} wk</b><span>→ {{ fmtDate(plan.eta) }}</span></div>
      <label class="field" style="margin-left:auto;min-width:200px">Pace: <b style="color:var(--ink)">{{ plan.pace }} h / week</b><input type="range" min="1" max="20" :value="plan.pace" @change="setPace"></label></div></div>

    <section v-for="p in phases" :key="p.n" class="phase">
      <div class="phase-head"><span class="pn">{{ p.n }}</span><h2>{{ p.info.name }}</h2><span class="muted">{{ p.info.hint }}</span><span class="chip" :class="{ ok: p.done === p.steps.length }" style="margin-left:auto">{{ p.done }}/{{ p.steps.length }} done</span></div>
      <div class="timeline">
        <div v-for="g in p.groups" :key="g.id" class="skill-block" :class="{ 'all-done': g.steps.every((s) => !s.todo) }">
          <div class="row spread wrap" style="margin-bottom:4px"><div class="row"><h3>{{ g.name }}</h3><span class="chip">{{ range(g) }}</span></div>
            <button class="btn sm ghost" type="button" @click="findResources(g.id)"><Icon name="compass" /> Resources</button></div>
          <div v-for="s in g.steps" :key="s.id" class="step" :class="{ 'is-next': s.next, finished: s.done || s.known }">
            <button v-if="s.known" class="check known" type="button" disabled title="Your profile is already at this level" aria-label="Already at this level"><Icon name="check" /></button>
            <button v-else class="check" :class="{ on: s.done }" type="button" :aria-pressed="s.done" :aria-label="`${s.done ? 'Mark not done' : 'Mark done'}: ${s.skillName} ${s.label}`" @click="app.toggleStep(s.id)"><Icon name="check" /></button>
            <div><div class="st-title">{{ s.label }} <span class="type" :class="s.type">{{ s.type }}</span> <span v-if="s.next" class="chip accent">Up next</span><span v-if="s.known" class="chip">Already at this level</span></div>
              <div class="st-desc">{{ s.desc }}<template v-if="s.done"> · <span style="color:var(--ok)">done {{ fmtDate(s.doneAt) }}</span></template></div></div>
            <div class="muted nowrap">{{ s.known ? '—' : '~' + s.hours + ' h' }}</div>
          </div>
        </div>
      </div>
    </section>

    <div v-if="cap" class="capstone"><span class="avatar lg" style="background:var(--accent)"><Icon name="flag" /></span><div><div class="eyebrow" style="margin:0">Phase 4 · Capstone</div><h3>{{ cap.desc }}</h3></div>
      <div><button v-if="cap.todo" class="btn primary" type="button" @click="app.toggleStep('cap')"><Icon name="check" /> Mark done</button><span v-else class="chip ok"><Icon name="check" /> Done</span></div></div>
  </div>
</template>
