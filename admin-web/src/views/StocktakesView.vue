<template>
  <div>
    <div class="kpis">
      <div class="kpi">
        <div class="lb">盘点单数</div>
        <div class="val">{{ total }}<small>单</small></div>
        <div class="sub">当前搜索条件下的全部盘点单</div>
      </div>
      <div class="kpi">
        <div class="lb">锁定中</div>
        <div class="val">{{ rows.filter((row) => row.status === 'locked').length }}<small>单</small></div>
        <div class="sub">本页进行中 · 锁定期间禁止出入库</div>
      </div>
      <div class="kpi">
        <div class="lb">本页明细数</div>
        <div class="val">{{ rows.reduce((sum, row) => sum + row.itemCount, 0) }}<small>项</small></div>
        <div class="sub">批次 × 库位逐项核对</div>
      </div>
      <div class="kpi">
        <div class="lb">已完成</div>
        <div class="val">{{ rows.filter((row) => row.status === 'finished').length }}<small>单</small></div>
        <div class="sub">本页已回写批次与库位占用</div>
      </div>
    </div>

    <div class="toolbar">
      <div class="search">
        <el-input
          v-model="keyword"
          placeholder="盘点单号 / 仓库名称"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
      </div>
      <el-button type="primary" plain @click="onSearch">搜索</el-button>
      <el-button @click="onReset">重置</el-button>
      <span class="grow"></span>
      <el-button type="primary" @click="openCreate">新建盘点</el-button>
    </div>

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

    <div class="card">
      <div class="card-h">
        <h2>盘点单</h2>
        <span class="hint">新建盘点即锁定仓库，录入实盘箱数后回写批次库存</span>
        <span class="grow"></span>
        <span class="hint">共 {{ total }} 条</span>
      </div>
      <div class="card-b flush">
        <div class="table-scroll">
          <el-table v-loading="loading" :data="rows" scrollbar-always-on>
          <el-table-column label="盘点单号" width="160">
            <template #default="{ row }">
              <span class="mono">{{ row.stocktakeNo }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="warehouseName" label="仓库" min-width="120" show-overflow-tooltip />
          <el-table-column label="状态" width="80">
            <template #default="{ row }">
              <span
                class="pill"
                :class="row.status === 'locked' ? 'wait' : row.status === 'finished' ? 'ok' : 'mute'"
              >
                {{ statusLabel(row.status) }}
              </span>
            </template>
          </el-table-column>
          <el-table-column prop="itemCount" label="明细数" width="76" align="right" class-name="num" />
          <el-table-column prop="note" label="备注" min-width="130" show-overflow-tooltip />
          <el-table-column label="锁定时间" width="150" class-name="mono nowrap">
            <template #default="{ row }">
              <span class="mono">{{ dateTime(row.lockedAt) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="完成时间" width="150" class-name="mono nowrap">
            <template #default="{ row }">
              <span class="mono">{{ dateTime(row.finishedAt) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="操作" width="120" fixed="right">
            <template #default="{ row }">
              <el-button link type="primary" @click="openDetail(row.id)">详情</el-button>
              <el-button
                link
                type="danger"
                :disabled="row.status === 'void'"
                @click="voidOne(row)"
              >
                作废
              </el-button>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无盘点单</b>新建盘点后在此查看进度</div>
          </template>
          </el-table>
        </div>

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

    <el-dialog v-model="createVisible" title="新建盘点" width="520px" :close-on-click-modal="false">
      <el-alert
        type="warning"
        :closable="false"
        show-icon
        title="创建后该仓库立即进入盘点锁定状态，禁止出入库操作。"
        class="page-alert"
      />
      <el-form ref="createFormRef" :model="createForm" :rules="createRules" label-width="90px">
        <el-form-item label="仓库" prop="warehouseId">
          <el-select v-model="createForm.warehouseId" placeholder="请选择仓库" filterable style="width: 100%">
            <el-option
              v-for="item in warehouses"
              :key="item.id"
              :label="`${item.code} · ${item.name}`"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="备注">
          <el-input
            v-model="createForm.note"
            type="textarea"
            :rows="2"
            maxlength="128"
            show-word-limit
            placeholder="选填"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="createVisible = false">取消</el-button>
          <el-button type="primary" :loading="creating" @click="submitCreate">创建并锁定</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog v-model="detailVisible" title="盘点详情" width="960px" top="6vh">
      <div v-if="detailLoading" v-loading="true" style="height: 180px" />
      <template v-else-if="detail">
        <el-descriptions :column="3" border size="small" class="page-alert">
          <el-descriptions-item label="盘点单号">
            <span class="mono">{{ detail.stocktakeNo }}</span>
          </el-descriptions-item>
          <el-descriptions-item label="仓库">{{ detail.warehouseName }}</el-descriptions-item>
          <el-descriptions-item label="状态">
            <span
              class="pill"
              :class="detail.status === 'locked' ? 'wait' : detail.status === 'finished' ? 'ok' : 'mute'"
            >
              {{ statusLabel(detail.status) }}
            </span>
          </el-descriptions-item>
          <el-descriptions-item label="锁定时间">{{ dateTime(detail.lockedAt) }}</el-descriptions-item>
          <el-descriptions-item label="完成时间">{{ dateTime(detail.finishedAt) }}</el-descriptions-item>
          <el-descriptions-item label="备注">{{ detail.note || '-' }}</el-descriptions-item>
        </el-descriptions>

        <el-table :data="detail.items" class="detail-table" size="small" max-height="380">
          <el-table-column label="批次号" width="165">
            <template #default="{ row }">
              <span class="mono">{{ row.batchNo }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="productName" label="品名" min-width="110" show-overflow-tooltip />
          <el-table-column prop="containerNo" label="柜号" min-width="120" show-overflow-tooltip />
          <el-table-column prop="bookBoxes" label="账面箱数" width="95" align="right" />
          <el-table-column label="实盘箱数" width="150">
            <template #default="{ row }">
              <el-input-number
                v-if="detail?.status === 'locked'"
                v-model="row.actualBoxes"
                :min="0"
                :step="1"
                :precision="0"
                size="small"
                controls-position="right"
              />
              <span v-else>{{ row.actualBoxes }}</span>
            </template>
          </el-table-column>
          <el-table-column label="差异箱数" width="95" align="right">
            <template #default="{ row }">
              <span :class="row.actualBoxes - row.bookBoxes === 0 ? '' : 'diff-text'">
                {{ row.actualBoxes - row.bookBoxes }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="账面体积" width="105" align="right">
            <template #default="{ row }">{{ measure(row.bookCbm) }}</template>
          </el-table-column>
          <el-table-column label="实盘体积" width="105" align="right">
            <template #default="{ row }">{{ measure(row.actualCbm) }}</template>
          </el-table-column>
          <el-table-column label="差异体积" width="105" align="right">
            <template #default="{ row }">{{ measure(row.actualCbm - row.bookCbm) }}</template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无明细</b>该盘点单没有需要核对的批次</div>
          </template>
        </el-table>
      </template>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="detailVisible = false">关闭</el-button>
          <el-button
            v-if="detail?.status === 'locked'"
            type="primary"
            :loading="finishing"
            @click="finish"
          >
            完成盘点
          </el-button>
        </div>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import type { FormInstance, FormRules } from 'element-plus'
import {
  createStocktake,
  finishStocktake,
  getStocktake,
  listStocktakes,
  listWarehouses,
  voidStocktake,
  type Stocktake,
  type StocktakeDetail,
  type Warehouse
} from '../api/business'
import { dateTime, errorMessage, measure, newRequestId } from '../utils/format'

const rows = ref<Stocktake[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(10)
const keyword = ref('')
const loading = ref(false)
const error = ref('')

const warehouses = ref<Warehouse[]>([])

const createVisible = ref(false)
const creating = ref(false)
const createRequestId = ref(newRequestId())
const createFormRef = ref<FormInstance>()
const createForm = reactive<{ warehouseId: number | undefined; note: string }>({
  warehouseId: undefined,
  note: ''
})
const createRules: FormRules = {
  warehouseId: [{ required: true, message: '请选择仓库', trigger: 'change' }]
}

const detailVisible = ref(false)
const detailLoading = ref(false)
const detail = ref<StocktakeDetail | null>(null)
const finishing = ref(false)

function statusLabel(status: string): string {
  switch (status) {
    case 'locked':
      return '锁定中'
    case 'finished':
      return '已完成'
    case 'void':
      return '已作废'
    default:
      return status
  }
}

function statusTag(status: string): 'warning' | 'success' | 'danger' | 'info' {
  switch (status) {
    case 'locked':
      return 'warning'
    case 'finished':
      return 'success'
    case 'void':
      return 'danger'
    default:
      return 'info'
  }
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listStocktakes({
      page: page.value,
      pageSize: pageSize.value,
      keyword: keyword.value.trim()
    })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    error.value = errorMessage(e, '盘点单加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
  }
}

async function loadWarehouseOptions() {
  try {
    const result = await listWarehouses({ page: 1, pageSize: 100 })
    warehouses.value = result.items
  } catch (e) {
    ElMessage.error(errorMessage(e, '仓库下拉加载失败'))
  }
}

function onSearch() {
  page.value = 1
  void load()
}

function onReset() {
  keyword.value = ''
  page.value = 1
  void load()
}

function onPageChange(value: number) {
  page.value = value
  void load()
}

function openCreate() {
  createForm.warehouseId = undefined
  createForm.note = ''
  createRequestId.value = newRequestId()
  createFormRef.value?.clearValidate()
  createVisible.value = true
}

async function submitCreate() {
  if (!createFormRef.value) return
  const valid = await createFormRef.value.validate().catch(() => false)
  if (!valid) return
  if (!createForm.warehouseId) return
  creating.value = true
  try {
    const result = await createStocktake({
      warehouseId: createForm.warehouseId,
      note: createForm.note,
      clientRequestId: createRequestId.value
    })
    ElMessage.success(`盘点单 ${result.stocktakeNo} 已创建并锁定仓库`)
    createVisible.value = false
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '创建盘点单失败'))
  } finally {
    creating.value = false
  }
}

async function openDetail(id: number) {
  detailVisible.value = true
  detailLoading.value = true
  detail.value = null
  try {
    detail.value = await getStocktake(id)
  } catch (e) {
    ElMessage.error(errorMessage(e, '盘点详情加载失败'))
  } finally {
    detailLoading.value = false
  }
}

async function finish() {
  if (!detail.value) return
  try {
    await ElMessageBox.confirm(
      `确认完成盘点单「${detail.value.stocktakeNo}」？差异将回写批次库存。`,
      '完成盘点',
      { type: 'warning', confirmButtonText: '确认完成', cancelButtonText: '取消' }
    )
  } catch {
    return
  }
  finishing.value = true
  try {
    const items = detail.value.items.map((item) => ({
      batchId: item.batchId,
      actualBoxes: item.actualBoxes
    }))
    detail.value = await finishStocktake(detail.value.id, items)
    ElMessage.success('盘点已完成')
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '完成盘点失败'))
  } finally {
    finishing.value = false
  }
}

async function voidOne(row: Stocktake) {
  try {
    await ElMessageBox.confirm(`确认作废盘点单「${row.stocktakeNo}」？`, '作废盘点单', {
      type: 'warning',
      confirmButtonText: '作废',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }
  try {
    await voidStocktake(row.id)
    ElMessage.success('盘点单已作废')
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '作废失败'))
  }
}

onMounted(() => {
  void loadWarehouseOptions()
  void load()
})
</script>

<style scoped>
.diff-text {
  color: var(--danger);
  font-weight: 600;
}

.detail-table :deep(.el-table__cell) {
  font-variant-numeric: tabular-nums;
}
</style>
