<template>
  <div class="app">
    <aside class="side">
      <div class="logo">
        <img class="logo-full" :src="logoOnDark" alt="GLORY 华荣物流" width="152" height="66" />
        <img class="logo-mark" :src="logoMarkOnDark" alt="" aria-hidden="true" width="30" height="48" />
        <small>WAREHOUSE CONSOLE</small>
      </div>

      <nav class="nav">
        <button
          v-for="item in visibleMenus"
          :key="item.path"
          type="button"
          :class="{ on: activePath === item.path }"
          @click="onSelect(item.path)"
        >
          <span class="ico">{{ item.icon }}</span>
          <span>{{ item.label }}</span>
        </button>
      </nav>

      <div class="side-foot">
        <div class="who">
          <div class="avatar">{{ avatarText }}</div>
          <div>
            <b>{{ displayName }}</b>
            <span>{{ roleDetail }}</span>
          </div>
        </div>
        <div class="side-links">
          <router-link v-if="hasPermission('user:view')" to="/users">账号权限</router-link>
          <button type="button" :disabled="signingOut" @click="onLogout">退出登录</button>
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
                <el-dropdown-item command="users" v-if="hasPermission('user:view')">账号与权限</el-dropdown-item>
                <el-dropdown-item command="logout" divided>退出登录</el-dropdown-item>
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
import logoOnDark from '../assets/brand/logo-on-dark.png'
import logoMarkOnDark from '../assets/brand/logo-mark-on-dark.png'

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
  { path: '/stocktakes', label: '盘点记录', icon: '☑', crumb: '全仓 / 盘点锁定', permission: 'stocktake:view' },
  { path: '/transfers', label: '转仓单', icon: '⇋', crumb: '全仓 / 仓间转移', permission: 'transfer:view' },
  { path: '/recon', label: '对账与杂费', icon: '¥', crumb: '全仓 / 按月结算', permission: 'recon:view' },
  { path: '/reports', label: '报表与结算单', icon: '≡', crumb: '全仓 / 明细报表', permission: 'report:view' },
  { path: '/customers', label: '客户与费率', icon: '☺', crumb: '全仓 / 计费规则', permission: 'customer:view' },
  { path: '/salespersons', label: '业务员管理', icon: '☷', crumb: '全仓 / 唛头归属', permission: 'salesperson:view' },
  { path: '/products', label: '品名管理', icon: '◫', crumb: '全仓 / 常用品', permission: 'product:view' },
  { path: '/devices', label: '设备绑定', icon: '⌨', crumb: '全仓 / 设备与仓库', permission: 'device:view' },
  { path: '/users', label: '账号与权限', icon: '☰', crumb: '系统 / 账号与权限', permission: 'user:view' }
]

const route = useRoute()
const router = useRouter()
const signingOut = ref(false)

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
  if (command === 'users') {
    await router.push('/users')
    return
  }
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
