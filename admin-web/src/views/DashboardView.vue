<template>
  <div>
    <el-alert
      v-if="error"
      :title="error"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" plain class="retry-button" @click="load">重试</el-button>
    </el-alert>

    <div v-if="loading && !summary" class="kpis">
      <div v-for="n in 4" :key="n" class="kpi">
        <el-skeleton :rows="2" animated />
      </div>
    </div>

    <template v-else>
      <div class="kpis">
        <div class="kpi">
          <div class="lb">在库批次</div>
          <div class="val">{{ summary?.inStockBatches ?? 0 }}<small>笔</small></div>
          <div class="sub">状态已确认且仍有库存</div>
        </div>
        <div class="kpi">
          <div class="lb">在库箱数</div>
          <div class="val">{{ summary?.inStockBoxes ?? 0 }}<small>箱</small></div>
          <div class="sub">所有在库批次剩余箱数合计</div>
        </div>
        <div class="kpi">
          <div class="lb">今日出库</div>
          <div class="val">{{ summary?.todayOutbound ?? 0 }}<small>单</small></div>
          <div class="sub">今日已确认出库单</div>
        </div>
        <div class="kpi">
          <div class="lb">盘点锁定</div>
          <div class="val">{{ summary?.lockedStocktakes ?? 0 }}<small>单</small></div>
          <div class="sub">
            {{ summary?.lockedStocktakes ? '盘点期间禁止出入库' : '当前无盘点锁定' }}
          </div>
        </div>
      </div>

      <div class="grid2">
        <div class="card">
          <div class="card-h">
            <h2>业务概览</h2>
            <span class="hint">数据来自后端汇总接口</span>
            <button class="more" type="button" :disabled="loading" @click="load">
              {{ loading ? '刷新中…' : '刷新 ›' }}
            </button>
          </div>
          <div class="card-b">
            <dl class="kv2">
              <dt>在库总体积</dt>
              <dd><b>{{ measure(summary?.inStockCbm) }}</b> m³</dd>
              <dt>已建档客户</dt>
              <dd><b>{{ summary?.totalCustomers ?? 0 }}</b> 个</dd>
              <dt>未收杂费</dt>
              <dd>
                <b :style="{ color: summary?.unpaidFees ? 'var(--danger)' : 'var(--brand)' }">
                  {{ summary?.unpaidFees ?? 0 }}
                </b>
                笔
              </dd>
              <dt>今日出库</dt>
              <dd>{{ summary?.todayOutbound ?? 0 }} 单</dd>
              <dt>盘点锁定</dt>
              <dd>{{ summary?.lockedStocktakes ?? 0 }} 单</dd>
            </dl>
            <p class="form-tip" style="margin: 12px 0 0">
              数据更新于 {{ lastUpdated || '——' }}，仓租金额随在库天数每日递增。
            </p>
          </div>
        </div>

        <div class="card">
          <div class="card-h">
            <h2>待处理</h2>
            <span class="hint">{{ issues.length }} 项</span>
          </div>
          <div class="card-b" style="padding-top: 4px; padding-bottom: 6px">
            <div v-if="!issues.length" class="empty">暂无待处理事项</div>
            <div v-for="item in issues" :key="item.title" class="issue">
              <span class="dot" :class="item.tone" />
              <div>
                <b>{{ item.title }}</b>
                <span>{{ item.desc }}</span>
              </div>
              <button class="go" type="button" @click="router.push(item.path)">查看 ›</button>
            </div>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="card-h">
          <h2>客户在库货量</h2>
          <span class="hint">按剩余体积计算占比，仅统计仍有库存的批次</span>
        </div>
        <div class="card-b flush">
          <el-table :data="summary?.customers ?? []" size="small">
            <el-table-column prop="customerName" label="客户" min-width="160" show-overflow-tooltip>
              <template #default="{ row }"><b>{{ row.customerName }}</b></template>
            </el-table-column>
            <el-table-column prop="batches" label="在库批次" width="100" align="right" />
            <el-table-column prop="boxes" label="箱数" width="90" align="right" />
            <el-table-column label="体积" width="110" align="right">
              <template #default="{ row }">{{ measure(row.volumeCbm) }} m³</template>
            </el-table-column>
            <el-table-column label="占比" min-width="200">
              <template #default="{ row }">
                <div class="bar-cell">
                  <div class="bar-track">
                    <div class="bar-fill" :style="{ width: Math.min(100, row.share) + '%' }" />
                  </div>
                  <span>{{ row.share }}%</span>
                </div>
              </template>
            </el-table-column>
            <template #empty>
              <div class="empty"><b>暂无在库货量</b>完成入库后这里会按客户汇总</div>
            </template>
          </el-table>
        </div>
      </div>

      <div class="card">
        <div class="card-h">
          <h2>常用入口</h2>
          <span class="hint">按当前账号权限显示</span>
        </div>
        <div class="card-b">
          <div class="quick-links">
            <el-button v-for="link in quickLinks" :key="link.path" plain @click="router.push(link.path)">
              {{ link.label }}
            </el-button>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { getDashboardSummary, type DashboardSummary } from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage, measure } from '../utils/format'

interface Issue {
  title: string
  desc: string
  tone: string
  path: string
}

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

const issues = computed<Issue[]>(() => {
  const list: Issue[] = []
  if (!summary.value) return list
  if (summary.value.lockedStocktakes > 0) {
    list.push({
      title: `${summary.value.lockedStocktakes} 个仓库处于盘点锁定`,
      desc: '锁定期间禁止出入库，完成盘点后自动解除',
      tone: 'blue',
      path: '/stocktakes'
    })
  }
  if (summary.value.unpaidFees > 0) {
    list.push({
      title: `${summary.value.unpaidFees} 笔杂费尚未收款`,
      desc: '在对账与杂费中标记已收',
      tone: 'red',
      path: '/recon'
    })
  }
  return list
})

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
