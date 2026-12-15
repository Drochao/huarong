<template>
  <div>
    <div class="page-head">
      <div>
        <h1>实时看板</h1>
        <p class="muted">
          {{ lastUpdated ? `数据更新于 ${lastUpdated}` : '数据来自后端汇总接口' }}
        </p>
      </div>
      <el-button :loading="loading" @click="load">刷新</el-button>
    </div>

    <el-alert
      v-if="error"
      :title="error"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" type="primary" plain class="retry-button" @click="load">重试</el-button>
    </el-alert>

    <div v-if="loading && !summary" class="stat-grid">
      <div v-for="n in 6" :key="n" class="stat-card">
        <el-skeleton :rows="2" animated />
      </div>
    </div>

    <template v-else>
      <div class="stat-grid">
        <div class="stat-card">
          <span class="stat-label">在库批次</span>
          <strong>{{ summary?.inStockBatches ?? 0 }}</strong>
          <span class="stat-note">状态已确认且仍有库存</span>
        </div>
        <div class="stat-card">
          <span class="stat-label">在库箱数</span>
          <strong>{{ summary?.inStockBoxes ?? 0 }}</strong>
          <span class="stat-note">所有在库批次剩余箱数合计</span>
        </div>
        <div class="stat-card">
          <span class="stat-label">今日出库</span>
          <strong>{{ summary?.todayOutbound ?? 0 }}</strong>
          <span class="stat-note">今日已确认出库单</span>
        </div>
        <div class="stat-card">
          <span class="stat-label">盘点锁定</span>
          <strong>{{ summary?.lockedStocktakes ?? 0 }}</strong>
          <span class="stat-note">进行中的盘点单</span>
        </div>
        <div class="stat-card">
          <span class="stat-label">未收杂费</span>
          <strong>{{ summary?.unpaidFees ?? 0 }}</strong>
          <span class="stat-note">未收杂费笔数</span>
        </div>
        <div class="stat-card">
          <span class="stat-label">客户数</span>
          <strong>{{ summary?.totalCustomers ?? 0 }}</strong>
          <span class="stat-note">已建档客户总数</span>
        </div>
      </div>

      <el-card shadow="never" class="panel-card">
        <template #header>
          <span>常用入口</span>
        </template>
        <div class="quick-links">
          <el-button v-for="link in quickLinks" :key="link.path" plain @click="router.push(link.path)">
            {{ link.label }}
          </el-button>
        </div>
      </el-card>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { getDashboardSummary, type DashboardSummary } from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage } from '../utils/format'

const router = useRouter()
const summary = ref<DashboardSummary | null>(null)
const loading = ref(false)
const error = ref('')
const lastUpdated = ref('')

const quickLinks = computed(() =>
  [
    { path: '/inbound', label: '新建入库', permission: 'movement:create' },
    { path: '/outbound', label: '新建出库', permission: 'movement:create' },
    { path: '/stock', label: '库存查询', permission: 'stock:view' },
    { path: '/recon', label: '对账与杂费', permission: 'recon:view' },
    { path: '/stocktakes', label: '盘点记录', permission: 'stocktake:view' }
  ].filter((link) => hasPermission(link.permission))
)

async function load() {
  loading.value = true
  error.value = ''
  try {
    summary.value = await getDashboardSummary()
    lastUpdated.value = new Date().toLocaleString('zh-CN', { hour12: false })
  } catch (e) {
    error.value = errorMessage(e, '看板数据加载失败')
  } finally {
    loading.value = false
  }
}

onMounted(load)
</script>
