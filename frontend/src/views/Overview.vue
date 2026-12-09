<script setup>
import { api } from '../api'
import { useApp } from '../stores/app'
import { useUserData } from '../composables'
import { fmtDate, first } from '../lib/helpers'
import Icon from '../components/Icon.vue'
import Ring from '../components/Ring.vue'
import LvBar from '../components/LvBar.vue'
import NeedsGoal from '../components/NeedsGoal.vue'
import DiscoverSection from '../components/DiscoverSection.vue'

const app = useApp()
const { data: plan } = useUserData((id) => (app.user.goal ? api.get(`/users/${id}/plan`) : null))
const { data: gapData } = useUserData((id) => (app.user.goal ? api.get(`/users/${id}/gaps`) : null))
</script>

<template>
  <div v-if="!app.user.goal">
    <div class="page-head"><div><div class="eyebrow">Welcome</div><h1>Hi {{ first(app.user.name) }}, where to next?</h1>
      <p>Start by choosing a goal — a role, a new stack or a project — and Waypoint will show the gap and build a path.</p></div></div>
    <NeedsGoal title="Pick a direction to begin." />
  </div>
  <div v-else-if="plan && gapData">
    <section class="hero">
      <div>
        <div class="row wrap" style="gap:8px"><span class="chip" style="background:rgba(255,255,255,.16);color:#fff;border:0"><Icon :name="app.dir(app.user.goal.direction).icon" /> {{ app.dir(app.user.goal.direction).label }}</span>
          <span v-if="app.role(app.user.goal.fromRole)" style="opacity:.85;font-size:14px">{{ app.role(app.user.goal.fromRole).title }} → {{ app.user.goal.title }}</span></div>
        <h1>{{ app.user.goal.title }}</h1>
        <p v-if="plan.nextId">Next up: <b>{{ plan.steps.find((s) => s.id === plan.nextId).skillName }} — {{ plan.steps.find((s) => s.id === plan.nextId).label }}</b>. About {{ plan.remaining }} h left, ready around <b>{{ fmtDate(plan.eta) }}</b> at {{ plan.pace }} h/week.</p>
        <p v-else>Every step is done — time to demo your capstone.</p>
        <div class="row wrap" style="margin-top:16px"><router-link class="btn primary" to="/path"><Icon name="route" /> Open learning path</router-link><router-link class="btn" to="/goal"><Icon name="swap" /> Change goal</router-link></div>
      </div>
      <Ring :pct="plan.pct" :size="112" :stroke="11" color="#ff8a6b" />
    </section>

    <nav class="journey" aria-label="Core flow">
      <router-link v-for="([id, t, s], i) in [['profile', 'Skill profile', app.user.skills.length + ' skills'], ['goal', 'Goal', app.user.goal.title], ['gap', 'Gap analysis', app.user.stats.gapCount + ' gaps'], ['path', 'Learning path', plan.todoCount + ' steps left'], ['progress', 'Progress', plan.pct + '% done']]" :key="id" :to="'/' + id">
        <span class="tick"><Icon name="check" /></span><small>Step {{ i + 1 }}</small><b>{{ t }}</b><small>{{ s }}</small></router-link>
    </nav>

    <div class="grid g2">
      <div class="card"><div class="card-head"><h2>Up next</h2><router-link to="/path" class="btn sm ghost">Full path <Icon name="chev" /></router-link></div>
        <div class="mini-list">
          <div v-for="s in plan.steps.filter((x) => x.todo).slice(0, 3)" :key="s.id" class="mini">
            <button class="check" type="button" :aria-label="`Mark ${s.skillName} ${s.label} done`" @click="app.toggleStep(s.id)"><Icon name="check" /></button>
            <div class="grow"><b>{{ s.skillName }}</b> — {{ s.label }}<div class="muted" style="font-size:13px">{{ s.desc }}</div></div><span class="chip">{{ s.hours }} h</span></div>
          <p v-if="!plan.todoCount" class="muted">Nothing left — nice work.</p>
        </div></div>
      <div class="card"><div class="card-head"><h2>Biggest gaps</h2><router-link to="/gap" class="btn sm ghost">All gaps <Icon name="chev" /></router-link></div>
        <div class="stack">
          <div v-for="g in gapData.gaps.filter((x) => x.delta > 0).slice(0, 4)" :key="g.id"><div class="row spread" style="margin-bottom:6px"><b>{{ g.name }}</b><span class="muted" style="font-size:13px">L{{ g.have }} → L{{ g.need }}</span></div><LvBar :have="g.have" :need="g.need" /></div>
          <p v-if="!app.user.stats.gapCount" class="muted">No gaps — you meet every target.</p>
        </div></div>
      <div class="card" style="grid-column:1/-1"><div class="card-head"><h2>Coach suggestion</h2><span class="chip brand"><Icon name="sparkles" /> Agent</span></div>
        <p v-if="plan.nextId">Based on your pace, finishing <b>{{ plan.steps.find((s) => s.id === plan.nextId).skillName }}</b> this week keeps you on track. Ask me to re-plan if the week gets busy.</p>
        <p v-else>You’re done! Pick your next goal.</p>
        <div class="row wrap" style="margin-top:12px"><button class="btn sm" type="button" @click="app.ask('What should I do next?')">What should I do next?</button><button class="btn sm" type="button" @click="app.ask('I only have 4 hours a week')">Re-plan for 4 h/week</button></div></div>
    </div>

    <DiscoverSection />
  </div>
  <div v-else class="card flat row"><span class="spin"></span><span>Loading your path…</span></div>
</template>
