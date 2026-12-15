import { createRouter, createWebHistory } from 'vue-router'
import { authState, loadMe } from '../stores/auth'
import LoginView from '../views/LoginView.vue'
import DashboardView from '../views/DashboardView.vue'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', redirect: '/dashboard' },
    { path: '/login', name: 'login', component: LoginView, meta: { public: true } },
    { path: '/dashboard', name: 'dashboard', component: DashboardView }
  ]
})

router.beforeEach(async (to) => {
  if (to.meta.public) {
    if (to.path === '/login' && authState.user) return '/dashboard'
    return true
  }

  if (!authState.user) {
    try {
      await loadMe()
    } catch {
      return { path: '/login', query: { redirect: to.fullPath } }
    }
  }
  return true
})

export default router
