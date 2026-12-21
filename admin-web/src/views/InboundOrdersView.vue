<template>
  <div>
    <div class="kpis">
      <div class="kpi">
        <div class="lb">入库单</div>
        <div class="val">{{ total }}<small>单</small></div>
        <div class="sub">当前筛选条件下的入库单总数</div>
      </div>
      <div class="kpi">
        <div class="lb">本页批次</div>
        <div class="val">{{ sum('batchCount') }}<small>批</small></div>
        <div class="sub">一单可归集多个批次</div>
      </div>
      <div class="kpi">
        <div class="lb">本页入库箱数</div>
        <div class="val">{{ sum('boxes') }}<small>箱</small></div>
        <div class="sub">{{ measure(sum('volumeCbm')) }} 方</div>
      </div>
      <div class="kpi">
        <div class="lb">本页杂费合计</div>
        <div class="val">{{ money(sum('feeTotal')) }}</div>
        <div class="sub">随单杂费按入库单归集</div>
      </div>
      <div class="kpi">
        <div class="lb">未挂单杂费</div>
        <div class="val" :class="{ 'kpi-alert': unlinkedTotal > 0 }">{{ unlinkedTotal }}<small>条</small></div>
        <div class="sub">引用本单批次但未挂到本单</div>
      </div>
    </div>

    <div class="toolbar">
      <div class="search">
        <el-input
          v-model="keyword"
          placeholder="入库单号 / 客户 / 备注"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
      </div>
      <el-select v-model="warehouseFilter" placeholder="全部仓库" clearable style="width: 160px" @change="onSearch">
        <el-option
          v-for="item in warehouses"
          :key="item.id"
          :label="`${item.code} · ${item.name}`"
          :value="item.id"
        />
      </el-select>
      <el-select v-model="statusFilter" placeholder="全部状态" clearable style="width: 130px" @change="onSearch">
        <el-option label="已确认" value="confirmed" />
        <el-option label="草稿" value="draft" />
        <el-option label="已作废" value="void" />
      </el-select>
      <el-button type="primary" plain @click="onSearch">搜索</el-button>
      <el-button @click="onReset">重置</el-button>
    </div>

    <el-alert v-if="error" :title="error" type="error" :closable="false" show-icon class="page-alert">
      <el-button size="small" plain class="retry-button" @click="load">重试</el-button>
    </el-alert>

    <div class="card">
      <div class="card-h">
        <h2>入库单</h2>
        <span class="hint">一张入库单归集多个批次与其随单杂费；历史批次未挂单时显示「无入库单」</span>
        <span class="grow"></span>
        <span class="hint">共 {{ total }} 条</span>
      </div>
      <div class="card-b flush">
        <div class="table-scroll">
          <el-table v-loading="loading" :data="rows" scrollbar-always-on>
            <el-table-column label="入库单号" width="170" fixed="left">
              <template #default="{ row }">
                <span class="mono">{{ row.inboundNo }}</span>
              </template>
            </el-table-column>
            <el-table-column label="入库日期" width="110">
              <template #default="{ row }">
                <span class="mono">{{ row.inboundAt }}</span>
              </template>
            </el-table-column>
            <el-table-column prop="customerName" label="客户" min-width="130" show-overflow-tooltip />
            <el-table-column prop="warehouseCode" label="仓库" width="90" />
            <el-table-column label="批次数" width="86" align="right">
              <template #default="{ row }">
                <span class="mono">{{ row.batchCount }}</span>
              </template>
            </el-table-column>
            <el-table-column label="箱数" width="90" align="right">
              <template #default="{ row }">
                <span class="mono">{{ row.boxes }}</span>
              </template>
            </el-table-column>
            <el-table-column label="体积" width="100" align="right">
              <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
            </el-table-column>
            <el-table-column label="杂费合计" width="110" align="right">
              <template #default="{ row }">
                <span class="mono">{{ money(row.feeTotal) }}</span>
                <span class="hint"> · {{ row.feeCount }} 项</span>
              </template>
            </el-table-column>
            <el-table-column label="未挂单" width="110">
              <template #default="{ row }">
                <el-tooltip
                  v-if="row.unlinkedFeeCount > 0"
                  content="有入库杂费引用了本单批次，但没有挂到本单（多为历史回填未匹配或后补杂费）"
                  placement="top"
                >
                  <span class="pill warning">{{ row.unlinkedFeeCount }} 条</span>
                </el-tooltip>
                <span v-else class="hint">—</span>
              </template>
            </el-table-column>
            <el-table-column label="来源" width="90">
              <template #default="{ row }">
                <span class="pill mute">{{ sourceLabel(row.source) }}</span>
              </template>
            </el-table-column>
            <el-table-column label="操作" width="90" fixed="right">
              <template #default="{ row }">
                <el-button link type="primary" @click="openDetail(row.id)">详情</el-button>
              </template>
            </el-table-column>
            <template #empty>
              <div class="empty"><b>暂无入库单</b>办公室与 App 的入库登记会在此归集</div>
            </template>
          </el-table>
        </div>
        <div class="scroll-hint">表格较宽，可左右滑动查看「未挂单 / 来源 / 操作」列</div>

        <div class="pager">
          <el-pagination
            layout="total, prev, pager, next"
            :total="total"
            :current-page="page"
            :page-size="pageSize"
            @current-change="onPageChange"
          />
        </div>
      </div>
    </div>

    <el-dialog
      v-model="detailVisible"
      title="入库单详情"
      class="wide-dialog"
      width="min(1080px, calc(100vw - 32px))"
      top="4vh"
    >
      <div v-if="detailLoading" v-loading="true" style="height: 180px" />
      <template v-else-if="detail">
        <el-descriptions :column="4" border size="small" class="page-alert">
          <el-descriptions-item label="入库单号">
            <span class="mono">{{ detail.inboundNo }}</span>
          </el-descriptions-item>
          <el-descriptions-item label="入库日期">{{ detail.inboundAt }}</el-descriptions-item>
          <el-descriptions-item label="客户">{{ detail.customerName }}</el-descriptions-item>
          <el-descriptions-item label="仓库">{{ detail.warehouseCode }}</el-descriptions-item>
          <el-descriptions-item label="状态">
            <span class="pill" :class="detail.status === 'confirmed' ? 'ok' : 'mute'">
              {{ statusLabel(detail.status) }}
            </span>
          </el-descriptions-item>
          <el-descriptions-item label="来源">{{ sourceLabel(detail.source) }}</el-descriptions-item>
          <el-descriptions-item label="设备码">{{ detail.deviceCode || '-' }}</el-descriptions-item>
          <el-descriptions-item label="未挂单杂费">
            <span :class="{ 'diff-text': detail.unlinkedFeeCount > 0 }">
              {{ detail.unlinkedFeeCount }} 条
            </span>
          </el-descriptions-item>
          <el-descriptions-item label="批次 / 箱数">
            批 {{ detail.batchCount }} · {{ detail.boxes }} 箱 · {{ measure(detail.volumeCbm) }} 方
          </el-descriptions-item>
          <el-descriptions-item label="杂费合计">
            {{ money(detail.feeTotal) }}（{{ detail.feeCount }} 项）
          </el-descriptions-item>
          <el-descriptions-item label="备注" :span="2">{{ detail.note || '-' }}</el-descriptions-item>
        </el-descriptions>

        <div class="detail-head">
          <h3>批次明细</h3>
          <span class="hint">历史批次若没有挂到入库单，入库单列显示「无入库单」</span>
        </div>
        <div class="dialog-hint">明细表较宽，可左右滑动查看右侧列</div>
        <el-table :data="detail.batches" class="detail-table" size="small" max-height="300" scrollbar-always-on>
          <el-table-column label="批次号" width="180">
            <template #default="{ row }">
              <span class="mono">{{ row.batchNo }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="productName" label="品名" min-width="110" show-overflow-tooltip />
          <el-table-column prop="slotCodes" label="库位" width="110" show-overflow-tooltip />
          <el-table-column prop="boxes" label="箱数" width="80" align="right" />
          <el-table-column label="体积" width="95" align="right">
            <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
          </el-table-column>
          <el-table-column label="在库" width="95" align="right">
            <template #default="{ row }">{{ row.remainingBoxes }} 箱</template>
          </el-table-column>
          <el-table-column label="入库日期" width="110">
            <template #default="{ row }">
              <span class="mono">{{ row.inboundAt }}</span>
            </template>
          </el-table-column>
          <el-table-column label="入库单" width="140">
            <template #default="{ row }">
              <span v-if="row.inboundId" class="mono">{{ detail.inboundNo }}</span>
              <span v-else class="pill mute">无入库单</span>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无批次</b>该入库单下没有批次</div>
          </template>
        </el-table>

        <div class="detail-head">
          <h3>杂费明细</h3>
          <span class="hint">随单杂费写入时即挂到本入库单；未挂单的杂费需人工核对</span>
        </div>
        <el-table :data="detail.fees" class="detail-table" size="small" max-height="260" scrollbar-always-on>
          <el-table-column label="杂费单号" width="160">
            <template #default="{ row }">
              <span class="mono">{{ row.feeNo }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="item" label="项目" min-width="120" show-overflow-tooltip />
          <el-table-column label="类别" width="80">
            <template #default="{ row }">
              <span class="pill mute">{{ categoryLabel(row.category) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="金额" width="100" align="right">
            <template #default="{ row }">
              <span class="mono">{{ money(row.amount) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="已付" width="90" align="right">
            <template #default="{ row }">
              <span class="mono">{{ money(row.paidAmount) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="费用日期" width="110">
            <template #default="{ row }">
              <span class="mono">{{ row.feeDate }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="refNo" label="关联批次" width="170" show-overflow-tooltip />
          <el-table-column label="挂单" width="96">
            <template #default="{ row }">
              <span v-if="row.inboundId" class="pill ok">已挂单</span>
              <span v-else class="pill danger">未挂单</span>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无杂费</b>该入库单没有随单杂费</div>
          </template>
        </el-table>
      </template>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="detailVisible = false">关闭</el-button>
        </div>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ElMessage } from 'element-plus'
import {
  getInboundOrder,
  listInboundOrders,
  listWarehouses,
  type InboundOrder,
  type InboundOrderDetail,
  type Warehouse
} from '../api/business'
import { errorMessage, measure, money } from '../utils/format'

const rows = ref<InboundOrder[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(10)
const keyword = ref('')
const warehouseFilter = ref<number | undefined>(undefined)
const statusFilter = ref('')
const loading = ref(false)
const error = ref('')
const warehouses = ref<Warehouse[]>([])

const unlinkedTotal = computed(() =>
  rows.value.reduce((sum, row) => sum + (row.unlinkedFeeCount ?? 0), 0)
)

function sum(key: 'batchCount' | 'boxes' | 'volumeCbm' | 'feeTotal'): number {
  return rows.value.reduce((acc, row) => acc + (row[key] ?? 0), 0)
}

function sourceLabel(source: string): string {
  switch (source) {
    case 'app':
      return 'App'
    case 'import':
      return '导入'
    case 'legacy':
      return '历史回填'
    default:
      return '办公室'
  }
}

function statusLabel(status: string): string {
  switch (status) {
    case 'confirmed':
      return '已确认'
    case 'draft':
      return '草稿'
    case 'void':
      return '已作废'
    default:
      return status
  }
}

function categoryLabel(category: string): string {
  return category === 'in' ? '入库' : category === 'out' ? '出库' : category
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listInboundOrders({
      page: page.value,
      pageSize: pageSize.value,
      keyword: keyword.value.trim(),
      warehouseId: warehouseFilter.value,
      status: statusFilter.value || undefined
    })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    error.value = errorMessage(e, '入库单加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
  }
}

async function loadWarehouseOptions() {
  try {
    warehouses.value = (await listWarehouses({ page: 1, pageSize: 100 })).items
  } catch (e) {
    ElMessage.error(errorMessage(e, '仓库下拉加载失败'))
  }
}

const detailVisible = ref(false)
const detailLoading = ref(false)
const detail = ref<InboundOrderDetail | null>(null)

async function openDetail(id: number) {
  detailVisible.value = true
  detailLoading.value = true
  detail.value = null
  try {
    detail.value = await getInboundOrder(id)
  } catch (e) {
    ElMessage.error(errorMessage(e, '入库单详情加载失败'))
  } finally {
    detailLoading.value = false
  }
}

function onSearch() {
  page.value = 1
  void load()
}

function onReset() {
  keyword.value = ''
  warehouseFilter.value = undefined
  statusFilter.value = ''
  page.value = 1
  void load()
}

function onPageChange(value: number) {
  page.value = value
  void load()
}

onMounted(() => {
  void loadWarehouseOptions()
  void load()
})
</script>

<style scoped>
/* 5 个 KPI：1024 下也保持一行，避免最后一张被拉伸成整行 */
.kpis .kpi {
  flex: 1 1 150px;
}

.kpi-alert {
  color: var(--danger);
}

.dialog-hint {
  display: none;
  margin-bottom: 6px;
  font-size: 12px;
  color: var(--ink-3);
}

@media (max-width: 1200px) {
  .dialog-hint {
    display: block;
  }
}

.scroll-hint {
  display: none;
  padding: 8px 16px 0;
  font-size: 12px;
  color: var(--ink-3);
}

@media (max-width: 1200px) {
  .scroll-hint {
    display: block;
  }
}

.diff-text {
  color: var(--danger);
  font-weight: 600;
}

.detail-head {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 14px 0 8px;
}

.detail-head h3 {
  margin: 0;
  font-size: 14px;
}

.detail-table :deep(.el-table__cell) {
  font-variant-numeric: tabular-nums;
}
</style>
