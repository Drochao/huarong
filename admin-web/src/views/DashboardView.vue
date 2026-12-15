<template>
  <div class="app-shell admin-layout">
    <aside class="sidebar">
      <div class="sidebar-brand">
        <strong>华荣仓储</strong>
        <span>管理后台</span>
      </div>
      <el-menu :default-active="activeKey" class="sidebar-menu" @select="onSelect">
        <el-menu-item v-for="item in visibleMenus" :key="item.key" :index="item.key">
          <span>{{ item.label }}</span>
          <el-tag
            v-if="isReadOnly(item)"
            size="small"
            type="info"
            effect="plain"
            class="menu-readonly"
          >
            只读
          </el-tag>
        </el-menu-item>
      </el-menu>
    </aside>

    <div class="main-column">
      <header class="topbar">
        <div class="topbar-title">
          <strong>华荣仓储</strong>
          <span>管理后台 MVP</span>
        </div>
        <div class="topbar-user">
          <el-tag size="small" effect="plain">{{ roleLabel }}</el-tag>
          <span class="user-name">{{ authState.user?.displayName ?? '未登录' }}</span>
          <el-button link type="primary" @click="onLogout">退出登录</el-button>
        </div>
      </header>

      <main class="dashboard">
        <template v-if="activeKey === 'dashboard'">
          <div class="page-head">
            <div>
              <h1>库存看板</h1>
              <p class="muted">占位页：真实库存接口尚未接入，本轮只验证登录链路与页面骨架。</p>
            </div>
            <el-tag type="warning" effect="plain">MVP 占位</el-tag>
          </div>

          <div class="stat-grid">
            <div class="stat-card">
              <span class="stat-label">在库 SKU</span>
              <strong>--</strong>
              <span class="stat-note">待接库存接口</span>
            </div>
            <div class="stat-card">
              <span class="stat-label">在库箱数</span>
              <strong>--</strong>
              <span class="stat-note">待接库存接口</span>
            </div>
            <div class="stat-card">
              <span class="stat-label">今日出库</span>
              <strong>--</strong>
              <span class="stat-note">待接单据接口</span>
            </div>
            <div class="stat-card">
              <span class="stat-label">待处理异常</span>
              <strong>--</strong>
              <span class="stat-note">待接盘点/对账</span>
            </div>
          </div>

          <el-card shadow="never" class="empty-card">
            <el-empty description="库存看板数据待接入">
              <span class="muted">下一阶段接入基础资料、库存余额和出入库记录。</span>
            </el-empty>
          </el-card>
        </template>

        <template v-else>
          <div class="page-head">
            <div>
              <h1>{{ activeMenu?.label }}</h1>
              <p class="muted">该页面待实现</p>
            </div>
            <el-tag type="info" effect="plain">待实现</el-tag>
          </div>

          <el-card shadow="never" class="empty-card">
            <el-empty :description="`${activeMenu?.label} · 该页面待实现`">
              <span class="muted">菜单已按权限收敛，页面内容将在后续版本接入。</span>
            </el-empty>
          </el-card>
        </template>
      </main>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { authState, hasPermission, signOut } from '../stores/auth'

interface NavItem {
  key: string
  label: string
  permission: string
  writePermission?: string
}

const NAV_ITEMS: NavItem[] = [
  { key: 'dashboard', label: '实时看板', permission: 'dashboard:view' },
  { key: 'stock', label: '在库明细', permission: 'stock:view' },
  { key: 'slot', label: '库位管理', permission: 'slot:view' },
  { key: 'mark', label: '唛头管理', permission: 'mark:view' },
  { key: 'record', label: '出入库记录', permission: 'record:view' },
  { key: 'stocktake', label: '盘点记录', permission: 'stocktake:view' },
  { key: 'movement', label: '转仓单', permission: 'movement:view' },
  { key: 'recon', label: '对账与杂费', permission: 'recon:view' },
  { key: 'report', label: '明细报表', permission: 'report:view' },
  { key: 'customer', label: '客户与费率', permission: 'customer:view', writePermission: 'customer:write' },
  { key: 'salesperson', label: '业务员管理', permission: 'salesperson:view' },
  { key: 'product', label: '品名管理', permission: 'product:view', writePermission: 'product:write' },
  { key: 'warehouse', label: '仓库管理', permission: 'warehouse:view' },
  { key: 'device', label: '设备绑定', permission: 'device:view' },
  { key: 'user', label: '账号与权限', permission: 'user:view' }
]

const router = useRouter()
const activeKey = ref('dashboard')

const visibleMenus = computed(() => NAV_ITEMS.filter((item) => hasPermission(item.permission)))
const activeMenu = computed(() => NAV_ITEMS.find((item) => item.key === activeKey.value) ?? null)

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

function isReadOnly(item: NavItem): boolean {
  return !!item.writePermission && !hasPermission(item.writePermission)
}

function onSelect(index: string) {
  activeKey.value = index
}

async function onLogout() {
  try {
    await signOut()
    await router.replace('/login')
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : '退出失败')
  }
}
</script>
