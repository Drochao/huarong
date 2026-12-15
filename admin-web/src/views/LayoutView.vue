<template>
  <div class="app-shell admin-layout">
    <aside class="sidebar">
      <div class="sidebar-brand">
        <strong>华荣仓储</strong>
        <span>管理后台</span>
      </div>
      <el-menu :default-active="activePath" class="sidebar-menu" @select="onSelect">
        <el-menu-item v-for="item in visibleMenus" :key="item.path" :index="item.path">
          <span>{{ item.label }}</span>
          <el-tag v-if="item.readOnly" size="small" type="info" effect="plain" class="menu-readonly">
            只读
          </el-tag>
        </el-menu-item>
      </el-menu>
    </aside>

    <div class="main-column">
      <header class="topbar">
        <div class="topbar-title">
          <strong>{{ currentTitle }}</strong>
          <span>仓储业务管理</span>
        </div>
        <div class="topbar-user">
          <el-tag size="small" effect="plain">{{ roleLabel }}</el-tag>
          <span class="user-name">{{ authState.user?.displayName ?? authState.user?.username ?? '未登录' }}</span>
          <el-button link type="primary" :loading="signingOut" @click="onLogout">退出登录</el-button>
        </div>
      </header>

      <main class="page">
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
  permission: string
  writePermission?: string
}

const NAV_ITEMS: NavItem[] = [
  { path: '/dashboard', label: '实时看板', permission: 'dashboard:view' },
  { path: '/stock', label: '库存查询', permission: 'stock:view' },
  { path: '/slots', label: '仓库与库位', permission: 'slot:view', writePermission: 'warehouse:write' },
  { path: '/inbound', label: '入库', permission: 'movement:create' },
  { path: '/outbound', label: '出库', permission: 'movement:create' },
  { path: '/records', label: '出入库记录', permission: 'record:view' },
  { path: '/stocktakes', label: '盘点记录', permission: 'stocktake:view' },
  { path: '/recon', label: '对账与杂费', permission: 'recon:view' },
  { path: '/reports', label: '报表与结算单', permission: 'report:view' },
  { path: '/customers', label: '客户与费率', permission: 'customer:view', writePermission: 'customer:write' },
  { path: '/products', label: '品名管理', permission: 'product:view', writePermission: 'product:write' },
  { path: '/devices', label: '设备绑定', permission: 'device:view', writePermission: 'device:write' },
  { path: '/users', label: '账号与权限', permission: 'user:view', writePermission: 'user:write' }
]

const route = useRoute()
const router = useRouter()
const signingOut = ref(false)

const visibleMenus = computed(() =>
  NAV_ITEMS.filter((item) => hasPermission(item.permission)).map((item) => ({
    ...item,
    readOnly: !!item.writePermission && !hasPermission(item.writePermission)
  }))
)

const activePath = computed(() => route.path)
const currentTitle = computed(
  () => NAV_ITEMS.find((item) => item.path === route.path)?.label ?? '管理后台'
)

const roleLabel = computed(() => {
  switch (authState.user?.role) {
    case 'admin':
      return '管理员'
    case 'clerk':
      return '文员'
    default:
      return '未知角色'
  }
})

function onSelect(path: string) {
  if (path !== route.path) void router.push(path)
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
