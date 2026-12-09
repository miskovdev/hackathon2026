<script setup>
import { ref, computed, reactive } from 'vue'
import { api } from '../api'
import { useApp } from '../stores/app'
import { useUserData } from '../composables'
import Icon from '../components/Icon.vue'
import Md from '../components/Md.vue'
import LvBar from '../components/LvBar.vue'
import NeedsGoal from '../components/NeedsGoal.vue'
import SkillPicker from '../components/SkillPicker.vue'

const app = useApp()
const { data, error } = useUserData((id) => (app.user.goal ? api.get(`/users/${id}/gaps`) : null))
const filter = ref('all')
const explain = reactive({})
const uid = () => app.user.id
const shown = computed(() => (data.value ? data.value.gaps.filter((g) => filter.value === 'all' || g.status === filter.value) : []))

const t = computed(() => (app.user.goal ? app.user.goal.targets : {}))
const have = (id) => app.level(id)
const st = (id) => (t.value[id] ? (have(id) >= t.value[id] ? 'ok' : have(id) > 0 ? 'warn' : 'bad') : have(id) ? 'na' : '')
const tree = computed(() => {
  const roots = new Map()
  for (const s of app.skills.filter((x) => !x.custom)) { const r = app.root(s.id); if (!roots.has(r.id)) roots.set(r.id, []); roots.get(r.id).push(s) }
  return [...roots.entries()].filter(([, l]) => l.some((s) => t.value[s.id] || have(s.id)))
    .sort((a, b) => b[1].filter((s) => t.value[s.id]).length - a[1].filter((s) => t.value[s.id]).length)
    .map(([rid, list]) => ({ root: app.skillMap.get(rid), inGoal: list.filter((s) => t.value[s.id]).length, nodes: list.filter((s) => s.id === rid || t.value[s.id] || have(s.id)) }))
})
const customIds = computed(() => Object.keys(t.value).map(Number).filter(app.isCustom))

const step = (g, d) => { const nl = g.need + d; if (nl >= 1 && nl <= 5) app.mutate(api.put(`/users/${uid()}/goal/targets/${g.id}`, { level: nl }), 'Target changed') }
const remove = (g) => app.mutate(api.del(`/users/${uid()}/goal/targets/${g.id}`), 'Removed ' + g.name)
const add = (s) => app.mutate(api.put(`/users/${uid()}/goal/targets/${s.id}`, { level: 3 }), 'Added ' + s.name)
const reset = () => app.mutate(api.post(`/users/${uid()}/goal/reset`), 'Reset')
async function why(g) {
  explain[g.id] = { loading: true }
  try {
    const r = await api.post('/agent/explain-skill', { userId: uid(), skillId: g.id, simulateOutage: app.simulateOutage })
    explain[g.id] = { text: r.data.text, source: r.source, error: r.error }
  } catch (e) { explain[g.id] = { text: 'Couldn’t reach the server: ' + e.message, source: 'fallback' } }
}
</script>

<template>
  <NeedsGoal v-if="!app.user.goal" title="The gap is calculated against a goal." />
  <div v-else-if="error" class="agent-note"><Icon name="alert" /><span>{{ error }}</span></div>
  <div v-else-if="data">
    <div class="page-head"><div><div class="eyebrow">Step 3 · Gap analysis</div><h1>{{ app.user.goal.title }}: what’s missing</h1><p>Targets come from the goal template and the skill graph. Add, remove or re-level any skill — the path updates and tells you what changed.</p></div>
      <button class="btn" type="button" :disabled="!app.user.goal.templateId" @click="reset"><Icon name="refresh" /> Reset to template</button></div>
    <div class="tiles"><div class="tile"><b>{{ data.counts.total }}</b><span>skills required</span></div><div class="tile ok"><b>{{ data.counts.met }}</b><span>already met</span></div><div class="tile warn"><b>{{ data.counts.upgrade }}</b><span>to upgrade</span></div><div class="tile bad"><b>{{ data.counts.missing }}</b><span>missing</span></div><div class="tile"><b>{{ data.fit }}%</b><span>goal fit</span></div></div>
    <div class="card"><div class="card-head wrap"><div class="seg" role="group" aria-label="Filter"><button v-for="[k, l] in [['all', 'All'], ['missing', 'Missing'], ['upgrade', 'Upgrade'], ['met', 'Met']]" :key="k" type="button" :aria-pressed="filter === k" @click="filter = k">{{ l }}</button></div>
      <div style="min-width:260px;flex:1;max-width:380px"><SkillPicker :exclude="Object.keys(t)" placeholder="Add a skill to this goal…" @pick="add" /></div></div>
      <div v-for="g in shown" :key="g.id" class="gap-row">
        <div><div class="skill-name">{{ g.name }}</div><div class="skill-crumb">{{ g.chain.length > 1 ? g.chain.slice(0, -1).join(' › ') : app.isCustom(g.id) ? 'custom skill' : 'root skill' }}</div></div>
        <div><div class="row spread" style="font-size:12.5px;margin-bottom:4px"><span class="muted">You: L{{ g.have }} {{ app.lv(g.have) }}</span><span class="muted">Target: L{{ g.need }}</span></div><LvBar :have="g.have" :need="g.need" /></div>
        <span class="chip" :class="g.status === 'met' ? 'ok' : g.status === 'upgrade' ? 'warn' : 'bad'">{{ g.status === 'met' ? 'Met' : g.status === 'upgrade' ? '+' + g.delta + ' level' + (g.delta > 1 ? 's' : '') : 'Missing' }}</span>
        <div class="row"><div class="stepper-num"><button type="button" :aria-label="`Lower target for ${g.name}`" @click="step(g, -1)">−</button><span>L{{ g.need }}</span><button type="button" :aria-label="`Raise target for ${g.name}`" @click="step(g, 1)">+</button></div>
          <button class="btn sm" type="button" @click="why(g)"><Icon name="sparkles" /> Why?</button>
          <button class="btn icon ghost danger" type="button" :aria-label="`Remove ${g.name} from goal`" :disabled="data.counts.total < 2" @click="remove(g)"><Icon name="x" /></button></div>
        <div v-if="explain[g.id]" class="explain">
          <template v-if="explain[g.id].loading"><span class="spin"></span> Asking the agent…</template>
          <template v-else><Md :text="explain[g.id].text" />
            <div v-if="explain[g.id].source === 'fallback'" class="muted" style="font-size:12.5px;margin-top:6px"><Icon name="alert" /> Fallback mode<template v-if="explain[g.id].error"> ({{ explain[g.id].error }})</template> — rule-based answer. <button class="btn sm ghost" type="button" @click="why(g)">Retry</button></div></template></div>
      </div>
      <div v-if="!shown.length" class="empty"><p>Nothing in this filter.</p></div>
    </div>
    <div class="sec-title"><h2>Skill graph</h2><div class="legend"><span><i class="dot ok"></i>met</span><span><i class="dot warn"></i>upgrade</span><span><i class="dot bad"></i>missing</span><span><i class="dot na"></i>have, not needed</span></div></div>
    <div class="tree">
      <div v-if="customIds.length" class="tree-col"><h4><span>Custom skills</span><span class="muted" style="font-weight:500;font-size:12px">{{ customIds.length }} in goal</span></h4>
        <div v-for="id in customIds" :key="id" class="node"><i class="dot" :class="st(id)"></i><span>{{ app.name(id) }}</span></div></div>
      <div v-for="col in tree" :key="col.root.id" class="tree-col"><h4><span>{{ col.root.name }}</span><span class="muted" style="font-weight:500;font-size:12px">{{ col.inGoal }} in goal</span></h4>
        <div v-for="s in col.nodes" :key="s.id" class="node" :class="{ child: s.id !== col.root.id }"><i class="dot" :class="st(s.id)"></i><span>{{ s.name }}</span></div></div>
    </div>
  </div>
</template>
