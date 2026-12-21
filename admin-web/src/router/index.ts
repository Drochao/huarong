import { createRouter, createWebHistory } from 'vue-router'
import { authState, hasPermission, loadMe } from '../stores/auth'

declare module 'vue-router' {
  interface RouteMeta {
    public?: boolean
    permission?: string
    title?: string
  }
}

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/login', name: 'login', component: () => import('../views/LoginView.vue'), meta: { public: true } },
    { path: '/403', name: 'forbidden', component: () => import('../views/ForbiddenView.vue'), meta: { public: true } },
    {
      path: '/',
      component: () => import('../views/LayoutView.vue'),
      children: [
        { path: '', redirect: '/dashboard' },
        {
          path: 'dashboard',
          name: 'dashboard',
          component: () => import('../views/DashboardView.vue'),
          meta: { permission: 'dashboard:view', title: '实时看板' }
        },
        {
          path: 'stock',
          name: 'stock',
          component: () => import('../views/StockView.vue'),
          meta: { permission: 'stock:view', title: '库存查询' }
        },
        {
          path: 'slots',
          name: 'slots',
          component: () => import('../views/SlotsView.vue'),
          meta: { permission: 'slot:view', title: '仓库与库位' }
        },
        {
          path: 'marks',
          name: 'marks',
          component: () => import('../views/MarksView.vue'),
          meta: { permission: 'mark:view', title: '唛头管理' }
        },
        {
          path: 'inbound',
          name: 'inbound',
          component: () => import('../views/InboundView.vue'),
          meta: { permission: 'movement:create', title: '入库' }
        },
        {
          path: 'outbound',
          name: 'outbound',
          component: () => import('../views/OutboundView.vue'),
          meta: { permission: 'movement:create', title: '出库' }
        },
        {
          path: 'records',
          name: 'records',
          component: () => import('../views/RecordsView.vue'),
          meta: { permission: 'record:view', title: '出入库记录' }
        },
        {
          path: 'inbound-orders',
          name: 'inboundOrders',
          component: () => import('../views/InboundOrdersView.vue'),
          meta: { permission: 'record:view', title: '入库单' }
        },
        {
          path: 'stocktakes',
          name: 'stocktakes',
          component: () => import('../views/StocktakesView.vue'),
          meta: { permission: 'stocktake:view', title: '盘点记录' }
        },
        {
          path: 'transfers',
          name: 'transfers',
          component: () => import('../views/TransfersView.vue'),
          meta: { permission: 'transfer:view', title: '转仓单' }
        },
        {
          path: 'recon',
          name: 'recon',
          component: () => import('../views/ReconView.vue'),
          meta: { permission: 'recon:view', title: '对账与杂费' }
        },
        {
          path: 'reports',
          name: 'reports',
          component: () => import('../views/ReportsView.vue'),
          meta: { permission: 'report:view', title: '明细报表' }
        },
        {
          path: 'customers',
          name: 'customers',
          component: () => import('../views/CustomersView.vue'),
          meta: { permission: 'customer:view', title: '客户与费率' }
        },
        {
          path: 'salespersons',
          name: 'salespersons',
          component: () => import('../views/SalespersonsView.vue'),
          meta: { permission: 'salesperson:view', title: '业务员管理' }
        },
        {
          path: 'products',
          name: 'products',
          component: () => import('../views/ProductsView.vue'),
          meta: { permission: 'product:view', title: '品名管理' }
        },
        {
          path: 'devices',
          name: 'devices',
          component: () => import('../views/DevicesView.vue'),
          meta: { permission: 'device:view', title: '设备绑定' }
        },
        {
          path: 'users',
          name: 'users',
          component: () => import('../views/UsersView.vue'),
          meta: { permission: 'user:view', title: '账号与权限' }
        }
      ]
    },
    { path: '/:pathMatch(.*)*', redirect: '/dashboard' }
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
