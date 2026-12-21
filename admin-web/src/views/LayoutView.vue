<template>
  <div class="app">
    <aside class="side" :class="{ collapsed }">
      <div class="logo">
        <span class="logo-mark">华</span>
        <div class="logo-text">
          <b>华荣仓储</b>
          <small>WAREHOUSE CONSOLE</small>
        </div>
      </div>

      <button
        class="side-toggle"
        type="button"
        :title="collapsed ? '展开菜单' : '收起菜单'"
        :aria-expanded="!collapsed"
        @click="toggleSidebar"
      >
        <span class="side-toggle-ico">{{ collapsed ? '»' : '«' }}</span>
        <span class="side-toggle-txt">{{ collapsed ? '展开' : '收起菜单' }}</span>
      </button>

      <nav class="nav">
        <el-tooltip
          v-for="item in visibleMenus"
          :key="item.path"
          :content="item.label"
          placement="right"
          :disabled="!collapsed"
          :show-after="120"
        >
          <button
            type="button"
            :class="{ on: activePath === item.path }"
            :aria-label="item.label"
            @click="onSelect(item.path)"
          >
            <span class="ico">{{ item.icon }}</span>
            <span class="nav-label">{{ item.label }}</span>
          </button>
        </el-tooltip>
      </nav>

      <div class="side-foot">
        <div class="who">
          <div class="avatar">{{ avatarText }}</div>
          <div class="who-text">
            <b>{{ displayName }}</b>
            <span>{{ roleDetail }}</span>
          </div>
        </div>
        <div class="side-links">
          <button
            type="button"
            :disabled="signingOut"
            :title="collapsed ? '退出登录' : undefined"
            @click="onLogout"
          >
            <svg
              class="logout-ico"
              viewBox="0 0 24 24"
              width="15"
              height="15"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              aria-hidden="true"
            >
              <path d="M18.4 6.6a9 9 0 1 1-12.8 0" />
              <path d="M12 2v8" />
            </svg>
            <span class="logout-label">退出登录</span>
          </button>
        </div>
      </div>
    </aside>

    <div class="main">
      <header class="topbar">
        <h1>{{ currentTitle }}</h1>
        <span class="crumb">{{ currentCrumb }}</span>
        <div class="right">
          <button class="bell" type="button" title="通知" @click="onBell">
            🔔<i />
          </button>
          <span class="role-pill" :class="{ clerk: authState.user?.role !== 'admin' }">
            {{ rolePill }}
          </span>
          <el-dropdown trigger="click" @command="onUserCommand">
            <span class="user-menu">
              <span class="avatar">{{ avatarText }}</span>
              <span class="user-name">{{ displayName }}</span>
            </span>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item command="logout">退出登录</el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </div>
      </header>

      <main class="content">
        <router-view />
      </main>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { authState, hasPermission, signOut } from '../stores/auth'
import { errorMessage } from '../utils/format'

interface NavItem {
  path: string
  label: string
  icon: string
  crumb: string
  permission: string
}

/* 菜单顺序对齐原型：看板 → 在库 → 库位 → 记录 → 盘点 → 对账 → 报表 → 客户 → 品名 → 设备 */
const NAV_ITEMS: NavItem[] = [
  { path: '/dashboard', label: '实时看板', icon: '▦', crumb: '全仓 / 今日', permission: 'dashboard:view' },
  { path: '/stock', label: '库存查询', icon: '▤', crumb: '全仓 / 当前在库', permission: 'stock:view' },
  { path: '/slots', label: '仓库与库位', icon: '▩', crumb: '全仓 / 容量与库位', permission: 'slot:view' },
  { path: '/marks', label: '唛头管理', icon: '◈', crumb: '全仓 / 客户唛头与短码', permission: 'mark:view' },
  { path: '/inbound', label: '入库', icon: '⇣', crumb: '仓储作业 / 入库登记', permission: 'movement:create' },
  { path: '/outbound', label: '出库', icon: '⇡', crumb: '仓储作业 / 出库登记', permission: 'movement:create' },
  { path: '/records', label: '出入库记录', icon: '⇄', crumb: '全仓 / 全部时间', permission: 'record:view' },
  { path: '/inbound-orders', label: '入库单', icon: '❐', crumb: '仓储作业 / 入库单归集', permission: 'record:view' },
  { path: '/stocktakes', label: '盘点记录', icon: '☑', crumb: '全仓 / 盘点锁定', permission: 'stocktake:view' },
  { path: '/transfers', label: '转仓单', icon: '⇋', crumb: '全仓 / 仓间转移', permission: 'transfer:view' },
  { path: '/recon', label: '对账与杂费', icon: '¥', crumb: '全仓 / 按月结算', permission: 'recon:view' },
  { path: '/reports', label: '明细报表', icon: '≡', crumb: '全仓 / 明细报表', permission: 'report:view' },
  { path: '/customers', label: '客户与费率', icon: '☺', crumb: '全仓 / 计费规则', permission: 'customer:view' },
  { path: '/salespersons', label: '业务员管理', icon: '☷', crumb: '全仓 / 唛头归属', permission: 'salesperson:view' },
  { path: '/products', label: '品名管理', icon: '◫', crumb: '全仓 / 常用品', permission: 'product:view' },
  { path: '/devices', label: '设备绑定', icon: '⌨', crumb: '全仓 / 设备与仓库', permission: 'device:view' },
  { path: '/users', label: '账号与权限', icon: '☰', crumb: '系统 / 账号与权限', permission: 'user:view' }
]

const route = useRoute()
const router = useRouter()
const signingOut = ref(false)

/* 侧栏收起状态：显式选择优先，否则 ≤1100px 默认收起 */
const SIDEBAR_COLLAPSED_KEY = 'huarong.sidebar.collapsed'

function readSidebarCollapsed(): boolean {
  const stored = localStorage.getItem(SIDEBAR_COLLAPSED_KEY)
  if (stored === '1') return true
  if (stored === '0') return false
  return window.innerWidth <= 1100
}

const collapsed = ref(readSidebarCollapsed())

function toggleSidebar() {
  collapsed.value = !collapsed.value
  localStorage.setItem(SIDEBAR_COLLAPSED_KEY, collapsed.value ? '1' : '0')
}

const visibleMenus = computed(() => NAV_ITEMS.filter((item) => hasPermission(item.permission)))
const activePath = computed(() => route.path)
const currentItem = computed(() => NAV_ITEMS.find((item) => item.path === route.path))
const currentTitle = computed(() => currentItem.value?.label ?? '管理后台')
const currentCrumb = computed(() => currentItem.value?.crumb ?? '华荣仓储 / 运营后台')

const displayName = computed(
  () => authState.user?.displayName ?? authState.user?.username ?? '未登录'
)
const avatarText = computed(() => displayName.value.trim().charAt(0) || '华')
const rolePill = computed(() => (authState.user?.role === 'admin' ? '管理员视图' : '文员视图'))
const roleDetail = computed(() =>
  authState.user?.role === 'admin' ? '管理员 · 全仓权限' : '办公室文员 · 业务权限'
)

function onSelect(path: string) {
  if (path !== route.path) void router.push(path)
}

function onBell() {
  ElMessage.info('暂无新的系统通知')
}

async function onUserCommand(command: string) {
  if (command === 'logout') await onLogout()
}

async function onLogout() {
  signingOut.value = true
  try {
    await signOut()
    await router.replace('/login')
  } catch (error) {
    ElMessage.error(errorMessage(error, '退出失败'))
  } finally {
    signingOut.value = false
  }
}
</script>
