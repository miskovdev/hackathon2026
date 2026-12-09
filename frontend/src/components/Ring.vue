<script setup>
import { computed } from 'vue'
const props = defineProps({ pct: Number, size: { type: Number, default: 84 }, stroke: { type: Number, default: 9 }, color: { type: String, default: 'var(--accent)' }, track: { type: String, default: 'rgba(255,255,255,.22)' } })
const r = computed(() => (props.size - props.stroke) / 2)
const c = computed(() => 2 * Math.PI * r.value)
</script>
<template>
  <span class="ring" :style="{ width: size + 'px', height: size + 'px' }" role="img" :aria-label="pct + ' percent'">
    <svg :width="size" :height="size">
      <circle :cx="size / 2" :cy="size / 2" :r="r" fill="none" :stroke="track" :stroke-width="stroke" />
      <circle :cx="size / 2" :cy="size / 2" :r="r" fill="none" :stroke="color" :stroke-width="stroke" stroke-linecap="round" :stroke-dasharray="c" :stroke-dashoffset="c * (1 - pct / 100)" />
    </svg>
    <span :style="{ fontSize: size / 3.6 + 'px' }">{{ pct }}%</span>
  </span>
</template>
