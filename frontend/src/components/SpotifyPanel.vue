<script setup>
// Focus-music widget. Playlists come from the API and are chosen by the goal's theme (cook → kitchen jazz, AI → synthwave …).
import { ref, computed, watch } from 'vue'
import Icon from './Icon.vue'
const props = defineProps({ music: Object, goalTitle: String, nextType: String })
const mood = ref(props.music.defaultMood)
const pick = ref(null)
watch(() => props.music, (m) => { mood.value = m.defaultMood; pick.value = null })
const moods = computed(() => Object.entries(props.music.moods || {}))
const lists = computed(() => {
  const m = props.music.playlists.filter((p) => p.mood === mood.value)
  return m.length ? m : props.music.playlists
})
const current = computed(() => lists.value.find((p) => p.id === pick.value) || lists.value[0])
</script>

<template>
  <div class="card spotify">
    <div class="card-head"><h2><Icon name="music" /> Focus session</h2></div>
    <p class="muted" style="font-size:13.5px;margin-bottom:12px">
      Playlists chosen for <b>{{ goalTitle }}</b>.
      <template v-if="nextType"> Your next step is a <b>{{ nextType }}</b> step, so we picked <b>{{ music.moods[music.defaultMood] }}</b>.</template>
    </p>
    <div class="mood" role="group" aria-label="Session mood">
      <button v-for="[k, l] in moods" :key="k" type="button" :aria-pressed="mood === k" @click="mood = k; pick = null">{{ l }}</button>
    </div>
    <div v-if="lists.length" class="row wrap" style="margin-bottom:10px">
      <button v-for="p in lists" :key="p.id" class="chip" type="button" :aria-pressed="current && current.id === p.id" @click="pick = p.id">{{ p.name }}</button>
    </div>
    <template v-if="current">
      <iframe :key="current.id" :title="`Spotify playlist: ${current.name}`" :src="`https://open.spotify.com/embed/playlist/${current.id}?utm_source=generator`" allow="autoplay; clipboard-write; encrypted-media; fullscreen; picture-in-picture" loading="lazy"></iframe>
      <p class="muted" style="font-size:13px;margin-top:10px">{{ current.blurb }} <a :href="`https://open.spotify.com/playlist/${current.id}`" target="_blank" rel="noopener">Open in Spotify</a></p>
    </template>
    <p v-else class="muted">No playlists for this theme yet.</p>
    <p v-if="music.searchUrl" class="muted" style="font-size:13px;margin-top:8px"><a :href="music.searchUrl" target="_blank" rel="noopener">Find more playlists for {{ goalTitle }} on Spotify</a></p>
  </div>
</template>
