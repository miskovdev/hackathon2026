<script setup>
// "Discover" lives inside the Overview: films, videos, articles and music themed to the current goal.
import { ref, watch, computed } from 'vue'
import { api } from '../api'
import { useApp } from '../stores/app'
import { useUserData } from '../composables'
import { thumbStyle, imdb } from '../lib/helpers'
import Icon from './Icon.vue'
import YouTubeCard from './YouTubeCard.vue'
import SpotifyPanel from './SpotifyPanel.vue'

const app = useApp()
const { data: gaps } = useUserData((id) => api.get(`/users/${id}/gaps`))
const { data: plan } = useUserData((id) => api.get(`/users/${id}/plan`))
const rec = ref(null)
const loading = ref(true)
const error = ref(null)
let seq = 0
async function load() {
  const my = ++seq
  loading.value = true
  try {
    const q = !app.user.goal.content && app.discSkill ? `?skillId=${app.discSkill}` : ''
    const r = await api.get(`/users/${app.user.id}/recommendations${q}`)
    if (my === seq) { rec.value = r; error.value = null }
  } catch (e) { if (my === seq) error.value = e.message } finally { if (my === seq) loading.value = false }
}
watch(() => [app.user, app.discSkill], load, { immediate: true })
const open = computed(() => (gaps.value ? gaps.value.gaps.filter((g) => g.delta > 0) : []))
const custom = computed(() => !!(rec.value && rec.value.custom))
</script>

<template>
  <section id="discover" class="disc-sec" aria-label="Discover">
    <div class="page-head" style="margin-bottom:14px"><div><div class="eyebrow">Discover</div>
      <h2 style="font-size:26px">Fuel for your path to {{ app.user.goal.title }}</h2>
      <p>Films, videos, articles and focus music chosen for this goal{{ custom ? ' by the agent' : ' and the skills still on your path' }}.</p></div></div>

    <div v-if="!custom && open.length" class="row wrap" style="margin-bottom:18px"><span class="muted">Focus on:</span>
      <button class="chip" type="button" :aria-pressed="!app.discSkill" @click="app.discSkill = null">All gaps</button>
      <button v-for="g in open.slice(0, 10)" :key="g.id" class="chip" type="button" :aria-pressed="app.discSkill === g.id" @click="app.discSkill = g.id">{{ g.name }}</button>
    </div>

    <div v-if="error" class="agent-note"><Icon name="alert" /><span>Couldn’t load recommendations: {{ error }}</span></div>
    <div v-else-if="!rec" class="card flat row"><span class="spin"></span><span>Finding videos, films and playlists for this goal…</span></div>
    <div v-else class="disc">
      <div>
        <template v-if="rec.movies.length">
          <div class="sec-title"><span class="chip accent"><Icon name="film" /></span><h2>Movies &amp; series that fit the theme</h2></div>
          <div class="poster-row">
            <a v-for="m in rec.movies" :key="m.title" class="poster" :href="imdb(m)" target="_blank" rel="noopener">
              <div class="art" :style="thumbStyle(m.title)"><small>{{ m.kind }}<template v-if="m.year"> · {{ m.year }}</template></small><b>{{ m.title }}</b></div>
              <div class="why">{{ m.why }}</div>
            </a>
          </div>
        </template>

        <div class="sec-title"><span class="chip accent"><Icon name="play" /></span><h2>Videos &amp; tutorials</h2>
          <span v-if="loading" class="spin" aria-label="Refreshing"></span></div>
        <div class="vid-grid"><YouTubeCard v-for="v in rec.videos" :key="v.youtubeId || v.title" :video="v" /></div>
        <p v-if="!rec.videos.length" class="muted">No videos match this skill yet.</p>

        <div class="sec-title"><span class="chip accent"><Icon name="book" /></span><h2>Articles &amp; docs</h2></div>
        <div class="card" style="padding:6px 16px">
          <a v-for="a in rec.articles" :key="a.url" class="art-row" :href="a.url" target="_blank" rel="noopener">
            <div><b>{{ a.title }}</b><div class="muted" style="font-size:13.5px">{{ a.why }}</div>
              <div class="row wrap" style="margin-top:6px"><span class="muted" style="font-size:12.5px">{{ a.source }}</span><span v-for="m in (a.matched || []).slice(0, 3)" :key="m" class="chip brand">{{ m }}</span></div></div>
            <Icon name="ext" />
          </a>
          <p v-if="!rec.articles.length" class="muted" style="padding:12px">No articles match this skill yet.</p>
        </div>
      </div>
      <aside class="sticky"><SpotifyPanel :music="rec.music" :goal-title="app.user.goal.title" :next-type="plan && plan.nextId ? (plan.steps.find((s) => s.id === plan.nextId) || {}).type : null" /></aside>
    </div>
  </section>
</template>
