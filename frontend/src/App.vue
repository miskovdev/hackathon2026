<script setup>
import { computed, onMounted, onBeforeUnmount } from 'vue'
import { useRoute } from 'vue-router'
import { useApp } from './stores/app'
import { NAV } from './router'
import { first } from './lib/helpers'
import Icon from './components/Icon.vue'
import Avatar from './components/Avatar.vue'
import CoachDrawer from './components/CoachDrawer.vue'
import Toasts from './components/Toasts.vue'

const app = useApp()
const route = useRoute()
onMounted(() => { app.init(); document.addEventListener('click', away); document.addEventListener('keydown', esc) })
onBeforeUnmount(() => { document.removeEventListener('click', away); document.removeEventListener('keydown', esc) })
const away = (e) => { if (app.menu && !e.target.closest('.who')) app.menu = false }
const esc = (e) => { if (e.key === 'Escape') { app.menu = false; app.coachOpen = false } }

const dark = computed(() => app.theme === 'dark' || (!app.theme && matchMedia('(prefers-color-scheme: dark)').matches))
const counts = computed(() => {
  const u = app.user; if (!u) return {}
  const s = u.stats
  return { profile: s.skillCount, gap: u.goal ? s.gapCount : '', path: u.goal ? s.todoCount : '', progress: u.goal ? s.pct + '%' : '' }
})
</script>

<template>
  <div v-if="app.bootError" class="boot"><div class="card"><div class="empty"><Icon name="alert" /><h3>Can’t reach the Waypoint API</h3><p>{{ app.bootError }}</p>
    <p class="muted">Start the backend with <code>cargo run</code> in <code>backend/</code> (port 8080).</p><button class="btn primary" @click="app.init()">Retry</button></div></div></div>
  <div v-else-if="!app.ready" class="boot"><span class="spin"></span></div>
  <template v-else>
    <a class="skip" href="#view">Skip to content</a>
    <div class="app">
      <aside class="side" aria-label="Primary">
        <div class="brand"><span class="brand-mark"><Icon name="route" /></span>Waypoint</div>
        <nav class="nav" aria-label="Sections">
          <template v-for="(n, i) in NAV" :key="i">
            <div v-if="n.sep" class="sep">{{ n.sep }}</div>
            <router-link v-else :to="n.path" :aria-current="route.name === n.name ? 'page' : null"><Icon :name="n.icon" /><span>{{ n.label }}</span>
              <span v-if="counts[n.name] !== undefined && counts[n.name] !== ''" class="num">{{ counts[n.name] }}</span></router-link>
          </template>
        </nav>
        <div class="side-foot"><span>Data lives in the Rust API’s database.</span><button class="btn sm" type="button" @click="app.resetDemo()"><Icon name="refresh" /> Reset demo</button></div>
      </aside>
      <div class="main">
        <header class="top">
          <div class="grow row wrap">
            <template v-if="app.user.goal"><span class="chip brand"><Icon :name="app.dir(app.user.goal.direction).icon" /> {{ app.user.goal.title }}</span><span class="crumb">{{ app.user.stats.pct }}% complete</span></template>
            <span v-else class="crumb">No goal selected</span>
          </div>
          <button class="btn accent" type="button" @click="app.coachOpen = true"><Icon name="sparkles" /> Ask the coach</button>
          <button class="btn icon ghost" type="button" aria-label="Toggle dark mode" @click="app.toggleTheme()"><Icon :name="dark ? 'sun' : 'moon'" /></button>
          <div class="who">
            <button class="who-btn" type="button" aria-haspopup="true" :aria-expanded="app.menu" @click="app.menu = !app.menu"><Avatar :user="app.user" /><span>{{ first(app.user.name) }}</span></button>
            <div v-if="app.menu" class="menu" role="menu">
              <button v-for="x in app.users" :key="x.id" role="menuitem" type="button" :aria-current="x.id === app.user.id ? 'true' : null" @click="app.switchUser(x.id)">
                <Avatar :user="x" /><span class="grow"><b>{{ x.name }}</b><br><span class="muted" style="font-size:12.5px">{{ x.roleTitle || 'No role' }} → {{ x.goalTitle || 'no goal' }}</span></span></button>
              <hr><button type="button" @click="app.menu = false; $router.push('/team')"><Icon name="users" /> Manage users…</button>
            </div>
          </div>
        </header>
        <main id="view" tabindex="-1"><router-view :key="app.user.id" /></main>
      </div>
    </div>
    <CoachDrawer />
    <Toasts />
  </template>
</template>
