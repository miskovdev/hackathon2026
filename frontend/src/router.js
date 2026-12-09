import { createRouter, createWebHashHistory } from 'vue-router'

export const NAV = [
  { name: 'overview', path: '/overview', label: 'Overview', icon: 'home' },
  { sep: 'Your journey' },
  { name: 'profile', path: '/profile', label: 'Skill profile', icon: 'user' },
  { name: 'goal', path: '/goal', label: 'Goal', icon: 'target' },
  { name: 'gap', path: '/gap', label: 'Gap analysis', icon: 'layers' },
  { name: 'path', path: '/path', label: 'Learning path', icon: 'route' },
  { name: 'progress', path: '/progress', label: 'Progress', icon: 'trend' },
  { sep: 'Manage' },
  { name: 'team', path: '/team', label: 'Team & skills', icon: 'users' }
]

export default createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', redirect: '/overview' },
    { path: '/discover', redirect: '/overview' },
    { path: '/overview', name: 'overview', component: () => import('./views/Overview.vue') },
    { path: '/profile', name: 'profile', component: () => import('./views/Profile.vue') },
    { path: '/goal', name: 'goal', component: () => import('./views/Goal.vue') },
    { path: '/gap', name: 'gap', component: () => import('./views/Gap.vue') },
    { path: '/path', name: 'path', component: () => import('./views/Path.vue') },
    { path: '/progress', name: 'progress', component: () => import('./views/Progress.vue') },
    { path: '/team', name: 'team', component: () => import('./views/Team.vue') },
    { path: '/:pathMatch(.*)*', redirect: '/overview' }
  ],
  scrollBehavior: (to) => (to.hash ? { el: to.hash, top: 90 } : { top: 0 })
})
