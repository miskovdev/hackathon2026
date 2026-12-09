<script setup>
import { ref, computed, watch, nextTick } from 'vue'
import { api } from '../api'
import { useApp } from '../stores/app'
import { first } from '../lib/helpers'
import Icon from './Icon.vue'
import Md from './Md.vue'

const app = useApp()
const input = ref('')
const body = ref(null)
const field = ref(null)
const quick = computed(() => {
  const g = app.user && app.user.goal
  return ['What should I do next?', 'I want to become a cook', 'I only have 4 hours a week'].concat(g ? [] : [])
})
const greeting = computed(() => `Hi ${first(app.user.name)} — I’m your path coach. Ask what to do next, why a skill is in your path, or tell me your situation and I’ll re-plan.`)
const msgs = computed(() => [{ role: 'bot', text: greeting.value }, ...app.msgs])
watch(() => [app.msgs.length, app.msgs.at(-1)?.loading, app.coachOpen], async () => { await nextTick(); if (body.value) body.value.scrollTop = body.value.scrollHeight; if (app.coachOpen && field.value && !app.coachBusy) field.value.focus() })
function send() { const q = input.value; input.value = ''; app.ask(q) }
</script>

<template>
  <aside class="coach" :class="{ open: app.coachOpen }" aria-label="Path coach" :aria-hidden="!app.coachOpen">
    <div class="coach-head"><span class="avatar" style="background:var(--accent)"><Icon name="sparkles" /></span>
      <div class="grow"><b>Path coach</b>
        <div class="muted" style="font-size:12.5px">{{ app.simulateOutage ? 'Model offline (simulated outage)' : app.ai.configured ? `LLM · ${app.ai.model}` : 'No AI key set — rule-based mode' }}</div></div>
      <button class="btn icon ghost" type="button" aria-label="Close coach" @click="app.coachOpen = false"><Icon name="x" /></button></div>
    <div ref="body" class="coach-body" aria-live="polite">
      <template v-for="(m, i) in msgs" :key="i">
        <div v-if="m.role === 'me'" class="msg me">{{ m.text }}</div>
        <div v-else class="msg bot">
          <span v-if="m.loading" class="dots"><i></i><i></i><i></i></span><Md v-else :text="m.text" />
          <div v-if="m.source === 'fallback'" class="muted" style="font-size:12.5px;margin-top:8px"><Icon name="alert" /> Fallback mode — answered by simple rules<template v-if="m.error"> ({{ m.error }})</template>.
            <button class="btn sm ghost" type="button" @click="app.retryAsk(m.q)">Retry with agent</button></div>
          <div v-if="m.actions && m.actions.length" class="actions"><button v-for="a in m.actions" :key="a.label" class="btn sm" type="button" @click="app.runAction(a, m.payload)">{{ a.label }}</button></div>
        </div>
      </template>
      <div v-if="app.msgs.length < 2" class="row wrap"><button v-for="q in quick" :key="q" class="chip" type="button" @click="app.ask(q)">{{ q }}</button></div>
    </div>
    <div class="coach-foot">
      <form @submit.prevent="send"><input ref="field" v-model="input" type="text" placeholder="Ask anything about your path…" aria-label="Message the coach" autocomplete="off"><button class="btn primary icon" aria-label="Send"><Icon name="right" /></button></form>
      <label class="toggle"><input v-model="app.simulateOutage" type="checkbox"> Simulate LLM outage</label>
    </div>
  </aside>
</template>
