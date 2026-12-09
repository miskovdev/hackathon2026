<script setup>
import { useApp } from '../stores/app'
import Icon from '../components/Icon.vue'
import GoalGuided from '../components/GoalGuided.vue'
import GoalDescribe from '../components/GoalDescribe.vue'

const app = useApp()
</script>

<template>
  <div class="page-head"><div><div class="eyebrow">Step 2 · Goal</div><h1>{{ app.user.goal ? 'Plan your next move' : 'Where are you heading?' }}</h1>
    <p>Move <b>up</b> in your track, <b>across</b> to a new one, learn a <b>new stack</b> or prepare for a <b>project</b> — or just describe who you want to become.</p></div>
    <div class="seg" role="group" aria-label="Goal input mode">
      <button type="button" :aria-pressed="app.wiz.mode === 'guided'" @click="app.wiz.mode = 'guided'"><Icon name="route" /> Guided</button>
      <button type="button" :aria-pressed="app.wiz.mode === 'describe'" @click="app.wiz.mode = 'describe'"><Icon name="sparkles" /> Who do you want to become?</button></div></div>
  <div v-if="app.user.goal" class="agent-note ok" style="margin-bottom:16px"><Icon name="flag" /><span>Current goal: <b>{{ app.user.goal.title }}</b> ({{ app.dir(app.user.goal.direction).label }}). Creating a new goal keeps your skill levels and finished steps.</span></div>
  <GoalDescribe v-if="app.wiz.mode === 'describe'" />
  <GoalGuided v-else />
</template>
