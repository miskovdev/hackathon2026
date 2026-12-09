<script setup>
import { api } from '../api'
import { useApp } from '../stores/app'
import Icon from '../components/Icon.vue'
import Avatar from '../components/Avatar.vue'
import Pips from '../components/Pips.vue'
import SkillPicker from '../components/SkillPicker.vue'

const app = useApp()
const uid = () => app.user.id

const saveUserBody = async (patch) => { try { const r = await api.put('/users/' + uid(), patch); app.user = r.user; app.refreshUsers() } catch (e) { app.fail(e) } }
function setLevel(s, lv) { app.mutate(api.put(`/users/${uid()}/skills/${s.id}`, { level: s.level === lv ? lv - 1 : lv })) }
function setYears(s, e) { app.mutate(api.put(`/users/${uid()}/skills/${s.id}`, { years: Math.max(0, +e.target.value || 0) })) }
function remove(s) { app.mutate(api.del(`/users/${uid()}/skills/${s.id}`)) }
async function add(sk) { const r = await app.mutate(api.put(`/users/${uid()}/skills/${sk.id}`, { level: 1, years: 0 })); if (r) app.toast(sk.name + ' added — set its level') }
</script>

<template>
  <div class="page-head"><div><div class="eyebrow">Step 1 · Skill profile</div><h1>{{ app.user.name }}’s skills</h1><p>Rate each skill honestly — levels drive the gap analysis. Completing path steps raises them automatically.</p></div>
    <div class="row"><Avatar :user="app.user" lg /></div></div>
  <div class="grid" style="grid-template-columns:300px minmax(0,1fr);align-items:start" id="profile-grid">
    <div class="stack">
      <div class="card"><h3 style="margin-bottom:12px">About</h3><div class="stack">
        <label class="field">Name<input type="text" :value="app.user.name" maxlength="80" @change="saveUserBody({ name: $event.target.value })"></label>
        <label class="field">Current role<select :value="app.user.roleId || ''" @change="saveUserBody({ roleId: $event.target.value })"><option value="">— not set —</option><option v-for="r in app.roles" :key="r.id" :value="r.id">{{ r.title }}</option></select></label>
        <label class="field">Years of experience<input type="number" min="0" max="50" :value="app.user.years" @change="saveUserBody({ years: +$event.target.value || 0 })"></label></div></div>
      <div class="card soft"><h3>Goal</h3><p class="muted" style="margin:6px 0 12px">{{ app.user.goal ? `${app.user.goal.title} · ${app.dir(app.user.goal.direction).label}` : 'No goal yet.' }}</p>
        <router-link class="btn sm" to="/goal"><Icon name="target" /> {{ app.user.goal ? 'Change goal' : 'Set a goal' }}</router-link></div>
      <div class="card soft"><h3 style="margin-bottom:8px">Level guide</h3><div v-for="i in 5" :key="i" class="row" style="padding:3px 0"><Pips :level="i" /><span style="font-size:13.5px"><b>{{ app.lv(i) }}</b></span></div></div>
    </div>
    <div class="card"><div class="card-head"><h2>Skills <span class="muted" style="font-weight:500">({{ app.user.skills.length }})</span></h2></div>
      <div style="margin-bottom:16px"><label class="field">Add a skill from the graph</label>
        <SkillPicker :exclude="app.user.skills.map((s) => s.id)" :placeholder="`Search ${app.skills.length} skills, e.g. Kubernetes`" @pick="add" /></div>
      <div v-if="app.user.skills.length" style="overflow-x:auto"><table class="table"><thead><tr><th>Skill</th><th>Level</th><th>Years</th><th><span class="sr">Remove</span></th></tr></thead><tbody>
        <tr v-for="s in app.user.skills" :key="s.id">
          <td><div class="skill-name">{{ s.name }} <span v-if="app.user.goal && app.user.goal.targets[s.id]" class="chip brand" :title="`Target level ${app.user.goal.targets[s.id]}`">goal L{{ app.user.goal.targets[s.id] }}</span></div>
            <div v-if="s.parents.length" class="skill-crumb">{{ s.parents.join(' › ') }}</div></td>
          <td><div class="row"><span class="pips"><button v-for="i in 5" :key="i" type="button" :class="{ on: i <= s.level }" :aria-label="`Set ${s.name} to ${app.lv(i)}`" @click="setLevel(s, i)"></button></span><span class="muted" style="font-size:13px;min-width:70px">{{ app.lv(s.level) }}</span></div></td>
          <td><input type="number" min="0" max="40" :value="s.years" :aria-label="`Years of experience with ${s.name}`" @change="setYears(s, $event)"></td>
          <td><button class="btn icon ghost danger" type="button" :aria-label="`Remove ${s.name}`" @click="remove(s)"><Icon name="trash" /></button></td></tr>
      </tbody></table></div>
      <div v-else class="empty"><Icon name="user" /><p>No skills yet — add your first one above.</p></div>
    </div>
  </div>
</template>
