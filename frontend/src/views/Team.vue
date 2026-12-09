<script setup>
import { ref, computed, onMounted, onBeforeUnmount } from 'vue'
import { api } from '../api'
import { useApp } from '../stores/app'
import { useUserData } from '../composables'
import { first } from '../lib/helpers'
import Icon from '../components/Icon.vue'
import Avatar from '../components/Avatar.vue'
import UserModal from '../components/UserModal.vue'
import ConfirmDelete from '../components/ConfirmDelete.vue'
import { useRouter } from 'vue-router'

const app = useApp()
const router = useRouter()
const { data: matrix, reload } = useUserData(() => api.get('/team/matrix'))
const modal = ref(null) // {kind:'edit'|'add'|'delete', person?}
const done = (changed) => { modal.value = null; if (changed) reload() }
const person = (id) => app.users.find((u) => u.id === id)

// Content library: AI-curated videos/articles/films/playlists stored in the database
const lib = ref(null)
const starting = ref(false)
let timer = null
async function loadLib() {
  clearTimeout(timer)
  try { lib.value = await api.get('/content/status') } catch { /* panel is optional */ }
  if (lib.value && lib.value.running > 0) timer = setTimeout(loadLib, 4000)
}
async function refreshAll() {
  starting.value = true
  try { const r = await api.post('/content/enrich', { all: true }); app.toast(`Refreshing ${r.started.length} roles in the background`, 'info'); await loadLib() } catch (e) { app.fail(e) } finally { starting.value = false }
}
const failed = computed(() => (lib.value ? lib.value.runs.filter((r) => r.status === 'failed') : []))
onMounted(loadLib)
onBeforeUnmount(() => clearTimeout(timer))
async function open(id, to) { await app.switchUser(id); if (to) router.push(to); else if (!to) router.push('/overview') }
</script>

<template>
  <div class="page-head"><div><div class="eyebrow">Manage</div><h1>Team &amp; skills</h1><p>Add people, switch between them, and compare skill levels at a glance. Dashed red cells are gaps against that person’s goal.</p></div><button class="btn primary" type="button" @click="modal = { kind: 'add' }"><Icon name="plus" /> Add person</button></div>
  <div class="card" style="padding:6px 16px"><div style="overflow-x:auto"><table class="table"><thead><tr><th>Person</th><th>Current role</th><th>Goal</th><th>Progress</th><th>Skills</th><th><span class="sr">Actions</span></th></tr></thead><tbody>
    <tr v-for="x in app.users" :key="x.id">
      <td><div class="row"><Avatar :user="x" /><div><b>{{ x.name }}</b> <span v-if="x.id === app.user.id" class="chip brand">viewing</span><div class="skill-crumb">{{ x.years }} yrs experience</div></div></div></td>
      <td>{{ x.roleTitle || '—' }}</td>
      <td><template v-if="x.goalTitle">{{ x.goalTitle }}<div class="skill-crumb">{{ app.dir(x.direction).label }}</div></template><span v-else class="muted">No goal</span></td>
      <td><div v-if="x.goalTitle" class="row"><div class="lvbar grow" style="min-width:70px"><i :style="{ width: x.stats.pct + '%', background: 'var(--ok)' }"></i></div><b>{{ x.stats.pct }}%</b></div><template v-else>—</template></td>
      <td>{{ x.stats.skillCount }}</td>
      <td><div class="row"><button class="btn sm" type="button" @click="open(x.id)">Open</button>
        <button class="btn icon ghost" type="button" :aria-label="`Edit ${x.name}`" @click="modal = { kind: 'edit', person: x }"><Icon name="edit" /></button>
        <button class="btn icon ghost danger" type="button" :aria-label="`Delete ${x.name}`" :disabled="app.users.length < 2" @click="modal = { kind: 'delete', person: x }"><Icon name="trash" /></button></div></td></tr>
  </tbody></table></div></div>

  <div class="sec-title"><h2>Skill matrix</h2><div class="legend"><span v-for="i in 5" :key="i"><i class="dot" :class="'l' + i" style="background:none;width:14px;height:14px;border-radius:4px"></i>L{{ i }}</span></div></div>
  <div v-if="matrix" class="card"><div class="heat" :style="{ gridTemplateColumns: `minmax(140px,auto) repeat(${matrix.skills.length},minmax(34px,1fr))` }">
    <span></span><span v-for="s in matrix.skills" :key="s.id" class="h">{{ s.name }}</span>
    <template v-for="r in matrix.rows" :key="r.userId">
      <button class="who-name" type="button" :title="`Open ${r.name}’s profile`" @click="open(r.userId, '/profile')"><Avatar v-if="person(r.userId)" :user="person(r.userId)" />{{ first(r.name) }}</button>
      <span v-for="s in matrix.skills" :key="s.id" class="cell" :class="[r.levels[s.id] ? 'l' + r.levels[s.id] : '', r.targets[s.id] && r.levels[s.id] < r.targets[s.id] ? 'gap' : '']"
        :title="`${r.name} · ${s.name}: L${r.levels[s.id]}${r.targets[s.id] ? ' (goal L' + r.targets[s.id] + ')' : ''}`">{{ r.levels[s.id] || '' }}</span>
    </template></div></div>

  <div v-if="lib" class="card" style="margin-top:18px">
    <div class="row spread wrap"><div><h2>Content library</h2>
      <p class="muted" style="margin-top:4px;max-width:62ch">Fresh videos, articles, films and playlists found by {{ lib.aiConfigured ? lib.model : 'the AI agent' }} for every role and generated career, verified (real video, publish date within {{ lib.settings.maxAgeYears }} years, working link, valid playlist) and stored in the database.</p></div>
      <button class="btn primary" type="button" :disabled="!lib.aiConfigured || starting || lib.running > 0" @click="refreshAll"><span v-if="lib.running > 0" class="spin"></span><Icon v-else name="refresh" /> {{ lib.running > 0 ? `Refreshing… (${lib.running})` : 'Refresh all roles' }}</button></div>
    <p v-if="!lib.aiConfigured" class="agent-note" style="margin-top:12px"><Icon name="alert" /><span>No AI key set. Add <code>AI_API_KEY</code> to <code>.env</code> and restart the backend to fetch fresh content.</span></p>
    <div class="lib-grid"><div><b>{{ lib.totals.videos }}</b><span class="muted">videos</span></div><div><b>{{ lib.totals.articles }}</b><span class="muted">articles</span></div><div><b>{{ lib.totals.movies }}</b><span class="muted">films &amp; series</span></div><div><b>{{ lib.totals.playlists }}</b><span class="muted">playlists</span></div><div><b>{{ lib.refreshed }}/{{ lib.goalCount }}+</b><span class="muted">roles refreshed</span></div></div>
    <p v-if="failed.length" class="muted" style="font-size:13px">Last errors: <template v-for="(f, i) in failed.slice(0, 3)" :key="f.goal_key">{{ i ? ' · ' : '' }}{{ f.title || f.goal_key }} — {{ f.error }}</template></p>
  </div>

  <UserModal v-if="modal && modal.kind !== 'delete'" :person="modal.person" @close="done" />
  <ConfirmDelete v-if="modal && modal.kind === 'delete'" :person="modal.person" @close="done" />
</template>
