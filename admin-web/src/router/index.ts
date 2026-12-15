import { createRouter, createWebHistory } from 'vue-router'
import { authState, hasPermission, loadMe } from '../stores/auth'
import LoginView from '../views/LoginView.vue'
import DashboardView from '../views/DashboardView.vue'
import ForbiddenView from '../views/ForbiddenView.vue'

declare module 'vue-router' {
  interface RouteMeta {
    public?: boolean
    permission?: string
  }
}

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', redirect: '/dashboard' },
    { path: '/login', name: 'login', component: LoginView, meta: { public: true } },
    { path: '/403', name: 'forbidden', component: ForbiddenView, meta: { public: true } },
    {
      path: '/dashboard',
      name: 'dashboard',
      component: DashboardView,
      meta: { permission: 'dashboard:view' }
    }
  ]
})

router.beforeEach(async (to) => {
  if (!authState.user && !to.meta.public) {
    try {
      await loadMe()
    } catch {
      return { path: '/login', query: { redirect: to.fullPath } }
    }
  }

  if (to.path === '/login' && authState.user) return '/dashboard'

  const permission = to.meta.permission
  if (permission && !hasPermission(permission)) {
    return { path: '/403', query: { from: to.fullPath }, replace: true }
  }

  return true
})

export default router
