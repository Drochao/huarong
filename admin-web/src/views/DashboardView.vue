<template>
  <div class="app-shell">
    <header class="topbar">
      <div class="topbar-title">
        <strong>华荣仓储</strong>
        <span>管理后台 MVP</span>
      </div>
      <div class="topbar-user">
        <span class="user-name">{{ authState.user?.displayName ?? '未登录' }}</span>
        <el-button link type="primary" @click="onLogout">退出登录</el-button>
      </div>
    </header>

    <main class="dashboard">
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
    </main>
  </div>
</template>

<script setup lang="ts">
import { onMounted } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { authState, loadMe, signOut } from '../stores/auth'

const router = useRouter()

onMounted(async () => {
  if (authState.user) return
  try {
    await loadMe()
  } catch {
    await router.replace('/login')
  }
})

async function onLogout() {
  try {
    await signOut()
    await router.replace('/login')
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : '退出失败')
  }
}
</script>
