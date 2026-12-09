<script setup>
// A video card with a real thumbnail, click-to-play embed (privacy-friendly youtube-nocookie player) and a direct link.
// When no verified video id exists, it degrades to a clearly-labelled YouTube search link instead of a dead preview.
import { ref } from 'vue'
import { thumbStyle } from '../lib/helpers'
import Icon from './Icon.vue'
const props = defineProps({ video: Object })
const playing = ref(false)
const imgFailed = ref(false)
</script>

<template>
  <article class="vid" :class="{ search: !video.youtubeId }">
    <template v-if="video.youtubeId">
      <div v-if="!playing" class="thumb yt" :style="imgFailed ? thumbStyle(video.title, 50) : null">
        <img v-if="!imgFailed" :src="video.thumbnail" :alt="`Preview of ${video.title}`" loading="lazy" @error="imgFailed = true">
        <button class="play" type="button" :aria-label="`Play ${video.title}`" @click="playing = true"><Icon name="play" /></button>
        <span v-if="video.channel" class="chan">{{ video.channel }}</span>
      </div>
      <div v-else class="yt-frame">
        <iframe :src="video.embedUrl + '?autoplay=1&rel=0&modestbranding=1'" :title="video.title" loading="lazy" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" allowfullscreen referrerpolicy="strict-origin-when-cross-origin"></iframe>
      </div>
    </template>
    <a v-else class="thumb" :href="video.searchUrl" target="_blank" rel="noopener" :style="thumbStyle(video.title, 50)" :aria-label="`Search YouTube for ${video.title}`">
      <span class="play"><Icon name="search" /></span><span v-if="video.channel" class="chan">{{ video.channel }}</span>
    </a>
    <div class="info">
      <a class="title" :href="video.watchUrl || video.searchUrl" target="_blank" rel="noopener">{{ video.title }}</a>
      <div class="row wrap"><span class="chip">{{ video.kind }}</span><span v-if="video.year" class="chip" :title="video.published ? `Published ${video.published}` : ''">{{ video.year }}</span><span v-if="!video.youtubeId" class="chip warn">Latest uploads</span><span v-if="video.ai" class="chip ok" title="Found by the AI agent and verified: the video exists and its publish date is recent">AI pick</span><span v-for="m in (video.matched || []).slice(0, 3)" :key="m" class="chip brand">{{ m }}</span></div>
      <div class="links">
        <a :href="video.watchUrl || video.searchUrl" target="_blank" rel="noopener"><Icon name="ext" />{{ video.youtubeId ? 'Watch on YouTube' : 'Search on YouTube' }}</a>
        <button v-if="video.youtubeId && playing" class="btn sm ghost" type="button" @click="playing = false">Close player</button>
      </div>
    </div>
  </article>
</template>
