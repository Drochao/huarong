<template>
  <div>
    <div class="kpis">
      <div class="kpi">
        <div class="lb">转仓单</div>
        <div class="val">{{ total }}<small>单</small></div>
        <div class="sub">当前筛选口径</div>
      </div>
      <div class="kpi">
        <div class="lb">累计转出体积</div>
        <div class="val">{{ measure(volumeTotal) }}<small>m³</small></div>
        <div class="sub">当前页已完成与待确认合计</div>
      </div>
      <div class="kpi">
        <div class="lb">待确认</div>
        <div class="val">{{ pendingCount }}<small>单</small></div>
        <div class="sub">确认后才扣减源仓</div>
      </div>
      <div class="kpi">
        <div class="lb">超限标记</div>
        <div class="val">{{ overCount }}<small>单</small></div>
        <div class="sub">目标库位容量不足但允许提交</div>
      </div>
    </div>

    <div class="toolbar">
      <el-select v-model="filters.status" placeholder="全部状态" clearable style="width: 130px">
        <el-option label="待确认" value="pending" />
        <el-option label="已完成" value="confirmed" />
        <el-option label="已取消" value="cancelled" />
        <el-option label="已撤销" value="reverted" />
      </el-select>
      <div class="search">
        <el-input
          v-model="filters.keyword"
          placeholder="转仓单号 / 批次号 / 柜号 / 唛头"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
      </div>
      <el-button type="primary" plain @click="onSearch">查询</el-button>
      <el-button @click="onReset">重置</el-button>
      <span class="grow" />
      <span class="note">共 {{ total }} 单</span>
      <el-button v-if="canWrite" type="primary" @click="openCreate">新建转仓</el-button>
    </div>

    <el-alert v-if="error" :title="error" type="error" :closable="false" show-icon class="page-alert">
      <el-button size="small" plain class="retry-button" @click="load">重试</el-button>
    </el-alert>

    <div class="card">
      <div class="card-h">
        <h2>转仓单</h2>
        <span class="hint">整批改仓；部分转仓拆出「原批次号-Tn」新批次，免租期延续</span>
      </div>
      <div class="card-b flush">
        <el-table v-loading="loading" :data="rows" size="small">
          <el-table-column label="转仓单号" width="150">
            <template #default="{ row }"><span class="mono">{{ row.transferNo }}</span></template>
          </el-table-column>
          <el-table-column prop="transferDate" label="日期" width="104" class-name="mono" />
          <el-table-column prop="customerName" label="客户" min-width="110" show-overflow-tooltip />
          <el-table-column label="源批次" min-width="150">
            <template #default="{ row }">
              <span class="mono">{{ row.sourceBatchNo }}</span>
              <span class="muted"> · {{ row.sourceWarehouseCode }}/{{ row.sourceSlotCode }}</span>
            </template>
          </el-table-column>
          <el-table-column label="转入" min-width="150">
            <template #default="{ row }">
              <span class="mono">{{ row.targetBatchNo || '待确认' }}</span>
              <span class="muted"> · {{ row.targetWarehouseCode }}/{{ row.targetSlotCode || '自动' }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="containerNo" label="柜号" min-width="100" class-name="mono" show-overflow-tooltip />
          <el-table-column prop="markNo" label="唛头" width="80" show-overflow-tooltip />
          <el-table-column label="箱数" width="72" align="right">
            <template #default="{ row }">{{ row.boxes }}</template>
          </el-table-column>
          <el-table-column label="体积" width="86" align="right">
            <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
          </el-table-column>
          <el-table-column label="状态" width="82">
            <template #default="{ row }">
              <span class="pill" :class="row.status === 'confirmed' ? 'ok' : row.status === 'pending' ? 'wait' : 'mute'">
                {{ statusLabel(row.status) }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="标记" width="76">
            <template #default="{ row }">
              <span v-if="row.slotOver === 1" class="pill danger">超限</span>
              <span v-else class="muted">—</span>
            </template>
          </el-table-column>
          <el-table-column v-if="canWrite" label="操作" width="200" fixed="right">
            <template #default="{ row }">
              <template v-if="row.status === 'pending'">
                <el-button link type="success" @click="confirmRow(row)">确认转仓</el-button>
                <el-button link type="danger" @click="cancelRow(row)">取消</el-button>
              </template>
              <template v-else-if="row.status === 'confirmed'">
                <el-button link type="primary" @click="goRecords">看流水</el-button>
                <el-button link type="danger" @click="revertRow(row)">撤销转仓</el-button>
              </template>
              <span v-else class="muted">—</span>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无转仓单</b>从当前在库批次发起转仓</div>
          </template>
        </el-table>
      </div>
      <div class="pager">
        <el-pagination
          layout="total, sizes, prev, pager, next"
          :total="total"
          :current-page="page"
          :page-size="pageSize"
          :page-sizes="[10, 20, 50, 100]"
          @current-change="onPageChange"
          @size-change="onSizeChange"
        />
      </div>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>当前在库</h2>
        <span class="hint">选择批次可直接带入新建转仓</span>
      </div>
      <div class="card-b flush">
        <el-table v-loading="stockLoading" :data="stockRows" size="small" max-height="320">
          <el-table-column label="批次" width="160">
            <template #default="{ row }"><span class="mono">{{ row.batchNo }}</span></template>
          </el-table-column>
          <el-table-column label="仓库/库位" width="130">
            <template #default="{ row }">
              <span class="wh-tag">{{ row.warehouseCode }}</span>
              <span class="mono">{{ row.slotCode }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="customerName" label="客户" min-width="110" show-overflow-tooltip />
          <el-table-column prop="productName" label="品名" min-width="100" show-overflow-tooltip />
          <el-table-column prop="containerNo" label="柜号" min-width="100" class-name="mono" show-overflow-tooltip />
          <el-table-column label="唛头/库位" min-width="110">
            <template #default="{ row }">{{ row.markNo || '—' }} / {{ row.slotCode }}</template>
          </el-table-column>
          <el-table-column label="箱数" width="72" align="right">
            <template #default="{ row }">{{ row.remainingBoxes }}</template>
          </el-table-column>
          <el-table-column label="体积" width="86" align="right">
            <template #default="{ row }">{{ measure(row.remainingCbm) }}</template>
          </el-table-column>
          <el-table-column prop="inboundAt" label="进仓日期" width="104" class-name="mono" />
          <el-table-column v-if="canWrite" label="操作" width="90" fixed="right">
            <template #default="{ row }">
              <el-button link type="primary" @click="openCreate(row)">转仓</el-button>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无在库批次</b>先完成入库再发起转仓</div>
          </template>
        </el-table>
      </div>
    </div>

    <el-dialog v-model="dialogVisible" title="新建转仓" width="580px" :close-on-click-modal="false">
      <el-form ref="formRef" :model="form" :rules="rules" label-width="110px">
        <el-form-item label="待转批次" prop="sourceBatchId">
          <el-select
            v-model="form.sourceBatchId"
            placeholder="请选择在库批次"
            filterable
            style="width: 100%"
            @change="onSourceChange"
          >
            <el-option
              v-for="item in stockRows"
              :key="item.id"
              :label="`${item.batchNo} · ${item.customerName} · ${item.warehouseCode}/${item.slotCode} · 剩余 ${item.remainingBoxes} 箱 / ${measure(item.remainingCbm)} m³`"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item v-if="selectedSource" label="源仓剩余">
          <span class="mono">
            {{ selectedSource.remainingBoxes }} 箱 / {{ measure(selectedSource.remainingCbm) }} m³ ·
            {{ selectedSource.warehouseCode }}/{{ selectedSource.slotCode }}
          </span>
        </el-form-item>
        <el-form-item label="转入仓库" prop="targetWarehouseId">
          <el-select v-model="form.targetWarehouseId" placeholder="请选择转入仓" filterable style="width: 100%" @change="onTargetWarehouseChange">
            <el-option
              v-for="item in targetWarehouses"
              :key="item.id"
              :label="`${item.code} · ${item.name}`"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="目标库位">
          <el-select
            v-model="form.targetSlotId"
            placeholder="选填，留空自动选择"
            clearable
            filterable
            :disabled="!form.targetWarehouseId"
            style="width: 100%"
          >
            <el-option
              v-for="item in targetSlots"
              :key="item.id"
              :label="`${item.code} · 剩余 ${measure(item.capacityCbm - item.usedCbm)} m³`"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="转出箱数">
          <el-input-number v-model="form.boxes" :min="1" :max="selectedSource?.remainingBoxes ?? 1" :precision="0" placeholder="留空 = 整批" style="width: 100%" />
        </el-form-item>
        <el-form-item label="转出体积">
          <el-input-number
            v-model="form.volumeCbm"
            :min="0"
            :max="selectedSource?.remainingCbm ?? 0"
            :precision="3"
            :step="1"
            placeholder="留空 = 整批"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item label="转仓日期">
          <el-date-picker v-model="form.transferDate" type="date" value-format="YYYY-MM-DD" style="width: 100%" />
        </el-form-item>
        <el-form-item label="备注">
          <el-input v-model="form.note" placeholder="选填" maxlength="128" />
        </el-form-item>
      </el-form>
      <p class="form-tip">
        整批转仓直接改仓库；部分转仓会生成「原批次号-Tn」新批次。目标库位容量不足只提示并标记超限，不阻断提交。
      </p>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="dialogVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submit">创建转仓单</el-button>
        </div>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import type { FormInstance, FormRules } from 'element-plus'
import {
  cancelTransfer,
  confirmTransfer,
  createTransfer,
  listStock,
  listTransfers,
  listWarehouseSlots,
  listWarehouses,
  revertTransfer,
  type Slot,
  type StockRow,
  type Transfer,
  type TransferInput,
  type Warehouse
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage, measure, newRequestId, todayText } from '../utils/format'

const router = useRouter()
const canWrite = computed(() => hasPermission('transfer:write'))

const rows = ref<Transfer[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(10)
const loading = ref(false)
const error = ref('')
const filters = reactive({ status: '', keyword: '' })

const volumeTotal = computed(() => rows.value.reduce((sum, row) => sum + row.volumeCbm, 0))
const pendingCount = computed(() => rows.value.filter((row) => row.status === 'pending').length)
const overCount = computed(() => rows.value.filter((row) => row.slotOver === 1).length)

const stockRows = ref<StockRow[]>([])
const stockLoading = ref(false)
const warehouses = ref<Warehouse[]>([])
const targetSlots = ref<Slot[]>([])

const dialogVisible = ref(false)
const submitting = ref(false)
const requestId = ref(newRequestId())
const formRef = ref<FormInstance>()
const form = reactive<{
  sourceBatchId: number | undefined
  targetWarehouseId: number | undefined
  targetSlotId: number | null
  boxes: number | null
  volumeCbm: number | null
  transferDate: string
  note: string
}>({
  sourceBatchId: undefined,
  targetWarehouseId: undefined,
  targetSlotId: null,
  boxes: null,
  volumeCbm: null,
  transferDate: todayText(),
  note: ''
})

const rules: FormRules = {
  sourceBatchId: [{ required: true, message: '请选择待转批次', trigger: 'change' }],
  targetWarehouseId: [{ required: true, message: '请选择转入仓库', trigger: 'change' }]
}

const selectedSource = computed(
  () => stockRows.value.find((row) => row.id === form.sourceBatchId) ?? null
)
const targetWarehouses = computed(() =>
  warehouses.value.filter(
    (item) => item.status === 'active' && item.id !== selectedSource.value?.warehouseId
  )
)

function statusLabel(status: string): string {
  switch (status) {
    case 'pending':
      return '待确认'
    case 'confirmed':
      return '已完成'
    case 'cancelled':
      return '已取消'
    case 'reverted':
      return '已撤销'
    default:
      return status
  }
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listTransfers({
      page: page.value,
      pageSize: pageSize.value,
      status: filters.status || undefined,
      keyword: filters.keyword.trim()
    })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    error.value = errorMessage(e, '转仓单加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
  }
}

async function loadStock() {
  stockLoading.value = true
  try {
    const result = await listStock({ page: 1, pageSize: 100 })
    stockRows.value = result.items
  } catch (e) {
    stockRows.value = []
    ElMessage.error(errorMessage(e, '在库批次加载失败'))
  } finally {
    stockLoading.value = false
  }
}

async function loadWarehouses() {
  try {
    const result = await listWarehouses({ page: 1, pageSize: 100 })
    warehouses.value = result.items
  } catch (e) {
    ElMessage.error(errorMessage(e, '仓库加载失败'))
  }
}

async function onTargetWarehouseChange() {
  form.targetSlotId = null
  targetSlots.value = []
  if (!form.targetWarehouseId) return
  try {
    targetSlots.value = await listWarehouseSlots(form.targetWarehouseId)
  } catch (e) {
    ElMessage.error(errorMessage(e, '目标库位加载失败'))
  }
}

function onSourceChange() {
  form.targetWarehouseId = undefined
  form.targetSlotId = null
  targetSlots.value = []
  form.boxes = null
  form.volumeCbm = null
}

function onSearch() {
  page.value = 1
  void load()
}

function onReset() {
  filters.status = ''
  filters.keyword = ''
  page.value = 1
  void load()
}

function onPageChange(value: number) {
  page.value = value
  void load()
}

function onSizeChange(value: number) {
  pageSize.value = value
  page.value = 1
  void load()
}

function openCreate(row?: StockRow) {
  form.sourceBatchId = row?.id
  form.targetWarehouseId = undefined
  form.targetSlotId = null
  form.boxes = null
  form.volumeCbm = null
  form.transferDate = todayText()
  form.note = ''
  targetSlots.value = []
  requestId.value = newRequestId()
  formRef.value?.clearValidate()
  dialogVisible.value = true
}

async function submit() {
  if (!formRef.value) return
  const valid = await formRef.value.validate().catch(() => false)
  if (!valid || !form.targetWarehouseId) return
  submitting.value = true
  try {
    const payload: TransferInput = {
      sourceBatchId: form.sourceBatchId as number,
      targetWarehouseId: form.targetWarehouseId,
      targetSlotId: form.targetSlotId,
      boxes: form.boxes ?? undefined,
      volumeCbm: form.volumeCbm ?? undefined,
      transferDate: form.transferDate,
      note: form.note,
      clientRequestId: requestId.value
    }
    const created = await createTransfer(payload)
    ElMessage.success(`转仓单 ${created.transferNo} 已创建，请在列表中确认`)
    dialogVisible.value = false
    await Promise.all([load(), loadStock()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '转仓单创建失败'))
  } finally {
    submitting.value = false
  }
}

async function confirmRow(row: Transfer) {
  try {
    await ElMessageBox.confirm(
      `确认将 ${row.boxes} 箱 / ${measure(row.volumeCbm)} m³ 从 ${row.sourceWarehouseCode} 转入 ${row.targetWarehouseCode}？`,
      '确认转仓',
      { type: 'warning', confirmButtonText: '确认转仓', cancelButtonText: '取消' }
    )
  } catch {
    return
  }
  try {
    const done = await confirmTransfer(row.id)
    ElMessage.success(
      done.slotOver === 1 ? '转仓已完成，目标库位超限已标记' : '转仓已完成'
    )
    await Promise.all([load(), loadStock()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '转仓确认失败'))
  }
}

async function cancelRow(row: Transfer) {
  try {
    await ElMessageBox.confirm(`确认取消转仓单 ${row.transferNo}？`, '取消转仓', {
      type: 'warning',
      confirmButtonText: '确认取消',
      cancelButtonText: '返回'
    })
  } catch {
    return
  }
  try {
    await cancelTransfer(row.id)
    ElMessage.success('转仓单已取消')
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '取消失败'))
  }
}

async function revertRow(row: Transfer) {
  let reason = ''
  try {
    const result = await ElMessageBox.prompt(
      `将 ${row.boxes} 箱 / ${measure(row.volumeCbm)} m³ 从 ${row.targetWarehouseCode} 转回 ${row.sourceWarehouseCode}，并合并回源批 ${row.sourceBatchNo}？`,
      '撤销转仓',
      {
        type: 'warning',
        confirmButtonText: '确认撤销',
        cancelButtonText: '返回',
        inputPlaceholder: '撤销原因（选填）',
        inputType: 'textarea'
      }
    )
    reason = result.value || ''
  } catch {
    return
  }
  try {
    await revertTransfer(row.id, {
      reason: reason.trim() || undefined,
      clientRequestId: newRequestId()
    })
    ElMessage.success('转仓已撤销，库存与库位占用已复原')
    await Promise.all([load(), loadStock()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '撤销转仓失败'))
  }
}

function goRecords() {
  void router.push('/records')
}

onMounted(() => {
  void Promise.all([load(), loadStock(), loadWarehouses()])
})
</script>
