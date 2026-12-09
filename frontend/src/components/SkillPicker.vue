<script setup>
import { ref, computed, useId } from 'vue'
import { useApp } from '../stores/app'
import Icon from './Icon.vue'

const props = defineProps({ exclude: { type: Array, default: () => [] }, placeholder: String, allowCreate: { type: Boolean, default: true } })
const emit = defineEmits(['pick'])
const app = useApp()
const q = ref('')
const open = ref(false)
const uid = useId()
const results = computed(() => {
  const s = q.value.trim().toLowerCase()
  const ex = new Set(props.exclude.map(Number))
  return app.skills.filter((x) => !ex.has(x.id) && (!s || x.name.toLowerCase().includes(s)))
    .sort((a, b) => (a.name.toLowerCase().startsWith(s) ? 0 : 1) - (b.name.toLowerCase().startsWith(s) ? 0 : 1) || a.name.localeCompare(b.name)).slice(0, 8)
})
const canCreate = computed(() => props.allowCreate && q.value.trim() && !app.skills.some((x) => x.name.toLowerCase() === q.value.trim().toLowerCase()))

function pick(s) { emit('pick', s); q.value = ''; open.value = false }
async function create() {
  try { pick(await app.createCustomSkill(q.value.trim())) } catch (e) { app.fail(e) }
}
</script>

<template>
  <div class="picker">
    <label class="sr" :for="uid">{{ placeholder }}</label>
    <input :id="uid" v-model="q" type="text" :placeholder="placeholder" autocomplete="off" @focus="open = true" @input="open = true" @keydown.esc="open = false">
    <div v-if="open" class="picker-results">
      <button v-if="canCreate" class="pick" type="button" @click="create"><Icon name="plus" />Create “{{ q.trim() }}” as a custom skill</button>
      <button v-for="s in results" :key="s.id" class="pick" type="button" @click="pick(s)"><Icon name="plus" />{{ s.name }}<span v-if="s.parentId" style="opacity:.7;font-weight:500"> · {{ app.name(s.parentId) }}</span></button>
      <span v-if="!results.length && !canCreate" class="muted" style="font-size:13px">No matching skills in the graph.</span>
      <button class="pick" type="button" style="justify-content:center;opacity:.7" @click="open = false">Close</button>
    </div>
  </div>
</template>
