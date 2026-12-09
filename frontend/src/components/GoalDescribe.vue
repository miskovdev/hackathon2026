<script setup>
// "Who do you want to become?" — free text → agent (LLM, with retry + rule-based fallback) → proposed goal.
import { ref, computed, watch } from 'vue'
import { api } from '../api'
import { useApp } from '../stores/app'
import Icon from './Icon.vue'
import Md from './Md.vue'

const app = useApp()
const w = computed(() => app.wiz)
const examples = ['I want to become a cook', 'I want to build AI products using my frontend background', 'I want to lead a team of engineers and own delivery', 'I want to be the person who keeps production reliable', 'I want to learn Go and write fast backend services']
const extras = ref({})
const res = computed(() => w.value.ai)
const d = computed(() => (res.value ? res.value.data : null))
const tpl = computed(() => (d.value && d.value.goalId ? app.role(d.value.goalId) : null))
const custom = computed(() => (d.value ? d.value.custom : null))
watch(d, (v) => { extras.value = Object.fromEntries((v ? v.extras : []).map((x) => [x.id, true])) })

async function ask() {
  const text = w.value.text.trim()
  if (!text) { app.toast('Describe who you want to become first', 'info'); return }
  w.value.loading = true; w.value.ai = null
  try {
    w.value.ai = await api.post('/agent/interpret-goal', { userId: app.user.id, text, simulateOutage: app.simulateOutage })
  } catch (e) { app.fail(e) } finally { w.value.loading = false }
}
function useGoal(id, dir) {
  const t = app.role(id)
  const ex = d.value && d.value.goalId === id ? d.value.extras.filter((x) => extras.value[x.id]).map((x) => ({ id: x.id, level: x.level })) : []
  app.wiz.direction = dir; app.wiz.targetId = id; app.startDraft(t, dir, ex); app.wiz.step = 3; app.wiz.mode = 'guided'
}
const dirOf = (g) => (g.kind === 'role' ? 'horizontal' : g.kind === 'stack' ? 'newstack' : 'project')
async function useCustom() { try { await app.startCustomDraft(custom.value) } catch (e) { app.fail(e) } }
const pct = (c) => Math.round(c * 100)
</script>

<template>
  <div class="grid" style="grid-template-columns:minmax(0,1.3fr) minmax(0,1fr);align-items:start" id="desc-grid">
    <div class="stack">
      <div class="card"><label class="field" for="wiz-text">Who do you want to become?</label>
        <textarea id="wiz-text" v-model="w.text" maxlength="600" placeholder="e.g. I want to become a cook — or build AI products using my frontend background…"></textarea>
        <div class="row wrap" style="margin-top:10px"><button v-for="t in examples" :key="t" class="chip" type="button" @click="w.text = t; w.ai = null">{{ t }}</button></div>
        <div class="row spread wrap" style="margin-top:14px"><label class="toggle"><input v-model="app.simulateOutage" type="checkbox"> Simulate LLM outage (shows the fallback)</label>
          <button class="btn primary" type="button" :disabled="w.loading" @click="ask"><Icon name="sparkles" /> Ask the agent</button></div></div>

      <div v-if="w.loading" class="card flat row"><span class="spin"></span><span>The agent is reading your goal and comparing it with your skill profile <span class="dots"><i></i><i></i><i></i></span></span></div>
      <template v-else-if="res">
        <div v-if="res.source === 'fallback'" class="agent-note"><Icon name="alert" /><div><b>Agent unavailable — using rule-based keyword matching.</b><br><span class="muted">{{ res.error }}. You can still continue; results are less personalised.</span>
          <div style="margin-top:8px"><button class="btn sm" type="button" @click="ask"><Icon name="refresh" /> Retry with agent</button></div></div></div>
        <div v-else class="agent-note ok"><Icon name="sparkles" /><span><b>Agent’s read</b> · answered by {{ app.ai.model }} using your profile.</span></div>

        <div class="card" style="margin-top:12px">
          <template v-if="custom">
            <div class="row spread wrap"><div><div class="muted" style="font-size:13px">Best match</div><h2>{{ custom.title }}</h2>
              <div class="row wrap" style="margin-top:6px"><span class="chip accent"><Icon name="swap" /> Career change · outside tech</span><span v-if="custom.generic" class="chip warn">Generic starter plan</span><span v-else-if="custom.origin === 'model'" class="chip ok"><Icon name="sparkles" /> AI-drafted plan</span><span v-else class="chip ok">Curated plan</span><span class="chip theme-tag"><Icon name="music" /> {{ custom.theme }} music</span></div></div>
              <div style="min-width:150px"><div class="muted" style="font-size:13px;margin-bottom:5px">Confidence {{ pct(d.confidence) }}%</div><div class="conf"><i :style="{ width: d.confidence * 100 + '%' }"></i></div></div></div>
            <ul style="margin:14px 0 0;padding-left:20px;display:grid;gap:6px"><li v-for="r in d.reasons" :key="r"><Md :text="r" /></li></ul><hr>
            <template v-if="custom.stages && custom.stages.length"><div class="muted" style="font-size:13px;margin-bottom:6px">Career ladder</div>
              <ol class="stages"><li v-for="(st, i) in custom.stages" :key="st.title"><span class="n">{{ i + 1 }}</span><span><b>{{ st.title }}</b><template v-if="st.note"><br><span class="muted" style="font-size:13px">{{ st.note }}</span></template></span></li></ol><hr></template>
            <div class="muted" style="font-size:13px;margin-bottom:4px">Proposed skills (editable next)</div>
            <div v-for="x in custom.skills" :key="x.name" class="row spread" style="padding:7px 0;border-bottom:1px solid var(--line)"><span><b>{{ x.name }}</b><br><span class="muted" style="font-size:13px">{{ x.why }}</span></span><span class="chip">L{{ x.level }} {{ app.lv(x.level) }}</span></div>
            <div class="row wrap" style="margin-top:16px"><button class="btn primary" type="button" @click="useCustom">Tune this goal <Icon name="right" /></button></div>
          </template>
          <template v-else-if="tpl">
            <div class="row spread wrap"><div><div class="muted" style="font-size:13px">Best match</div><h2>{{ tpl.title }}</h2>
              <div class="row" style="margin-top:6px"><span class="chip brand"><Icon :name="app.dir(d.direction).icon" /> {{ app.dir(d.direction).label }}</span></div></div>
              <div style="min-width:150px"><div class="muted" style="font-size:13px;margin-bottom:5px">Confidence {{ pct(d.confidence) }}%</div><div class="conf"><i :style="{ width: d.confidence * 100 + '%' }"></i></div></div></div>
            <ul style="margin:14px 0 0;padding-left:20px;display:grid;gap:6px"><li v-for="r in d.reasons" :key="r"><Md :text="r" /></li></ul>
            <template v-if="d.extras.length"><hr><div class="muted" style="font-size:13px;margin-bottom:8px">The agent suggests adding</div>
              <label v-for="x in d.extras" :key="x.id" class="row" style="padding:4px 0"><input v-model="extras[x.id]" type="checkbox"><span><b>{{ app.name(x.id) }}</b> <span class="muted">— {{ x.why }}</span></span></label></template>
            <div class="row wrap" style="margin-top:16px"><button class="btn primary" type="button" @click="useGoal(tpl.id, d.direction)">Tune this goal <Icon name="right" /></button>
              <button v-for="id in d.alternatives" :key="id" class="btn sm" type="button" @click="useGoal(id, dirOf(app.role(id)))">or {{ app.role(id).title }}</button></div>
          </template>
          <p v-else>{{ d.reasons[0] }}</p>
        </div>
      </template>
    </div>
    <div class="card soft"><h3>How this works</h3>
      <p class="muted" style="margin-top:8px">The agent compares your words with {{ app.goals.length }} role, stack and project templates and with the skills already in your profile. For careers outside tech it drafts a skill list, a capstone, videos, films and a matching music theme. You can edit everything before the path is created.</p><hr>
      <p class="muted" style="font-size:13.5px">If the model is slow, down or answers badly, Waypoint retries once and then falls back to deterministic keyword matching — and says so — so the flow never blocks. Plan numbers always come from the planner, never from the model.</p></div>
  </div>
</template>
