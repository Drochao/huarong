<template>
  <div>
    <div class="kpis">
      <div class="kpi">
        <div class="lb">盘点单数</div>
        <div class="val">{{ total }}<small>单</small></div>
        <div class="sub">当前筛选条件下的全部盘点单</div>
      </div>
      <div class="kpi">
        <div class="lb">盘点中</div>
        <div class="val">{{ rows.filter((row) => row.status === 'locked').length }}<small>单</small></div>
        <div class="sub">本页进行中 · 锁定期间禁止出入库</div>
      </div>
      <div class="kpi">
        <div class="lb">待审核</div>
        <div class="val">{{ pendingTotal }}<small>单</small></div>
        <div class="sub">全部待审核 · 审核通过才调账</div>
      </div>
      <div class="kpi">
        <div class="lb">本页明细</div>
        <div class="val">{{ rows.reduce((sum, row) => sum + row.itemCount, 0) }}<small>项</small></div>
        <div class="sub">已盘 {{ rows.reduce((sum, row) => sum + row.countedCount, 0) }} 项</div>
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
      <el-select v-model="statusFilter" placeholder="全部状态" clearable style="width: 140px" @change="onSearch">
        <el-option label="盘点中" value="locked" />
        <el-option label="待审核" value="submitted" />
        <el-option label="已通过" value="approved" />
        <el-option label="已驳回" value="rejected" />
        <el-option label="已作废" value="void" />
      </el-select>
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
        <span class="hint">提交后进入待审核；管理员审核通过才按差异调整库存并写调账流水</span>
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
          <el-table-column label="状态" width="90">
            <template #default="{ row }">
              <span class="pill" :class="statusClass(row.status)">
                {{ statusLabel(row.status) }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="已盘 / 明细" width="110" align="right">
            <template #default="{ row }">
              <span class="mono">{{ row.countedCount }} / {{ row.itemCount }}</span>
            </template>
          </el-table-column>
          <el-table-column label="差异箱数" width="100" align="right">
            <template #default="{ row }">
              <span v-if="row.countedCount > 0" :class="diffClass(row.diffBoxes)">
                {{ signed(row.diffBoxes) }}
              </span>
              <span v-else class="hint">—</span>
            </template>
          </el-table-column>
          <el-table-column label="差异体积" width="110" align="right">
            <template #default="{ row }">
              <span v-if="row.countedCount > 0" :class="diffClass(row.diffCbm)">
                {{ signedMeasure(row.diffCbm) }}
              </span>
              <span v-else class="hint">—</span>
            </template>
          </el-table-column>
          <el-table-column prop="note" label="备注" min-width="120" show-overflow-tooltip />
          <el-table-column label="锁定时间" width="150" class-name="mono nowrap">
            <template #default="{ row }">
              <span class="mono">{{ dateTime(row.lockedAt) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="提交时间" width="150" class-name="mono nowrap">
            <template #default="{ row }">
              <span class="mono">{{ dateTime(row.submittedAt) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="审核" width="160">
            <template #default="{ row }">
              <template v-if="row.reviewedAt">
                <span class="mono">{{ dateTime(row.reviewedAt) }}</span>
                <span class="hint"> · {{ row.reviewedBy }}</span>
              </template>
              <span v-else class="hint">-</span>
            </template>
          </el-table-column>
          <el-table-column label="操作" width="120" fixed="right">
            <template #default="{ row }">
              <el-button link type="primary" @click="openDetail(row.id)">详情</el-button>
              <el-button
                link
                type="danger"
                :disabled="!canVoid(row.status)"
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
        <div class="scroll-hint">表格较宽，可左右滑动查看「差异箱数 / 差异体积 / 审核 / 操作」列</div>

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

    <el-dialog
      v-model="detailVisible"
      title="盘点详情"
      class="wide-dialog"
      width="min(1080px, calc(100vw - 32px))"
      top="4vh"
    >
      <div v-if="detailLoading" v-loading="true" style="height: 180px" />
      <template v-else-if="detail">
        <el-descriptions :column="4" border size="small" class="page-alert">
          <el-descriptions-item label="盘点单号">
            <span class="mono">{{ detail.stocktakeNo }}</span>
          </el-descriptions-item>
          <el-descriptions-item label="仓库">{{ detail.warehouseName }}</el-descriptions-item>
          <el-descriptions-item label="状态">
            <span class="pill" :class="statusClass(detail.status)">
              {{ statusLabel(detail.status) }}
            </span>
          </el-descriptions-item>
          <el-descriptions-item label="盘点进度">
            已盘 {{ detail.countedCount }} / 明细 {{ detail.itemCount }}
            <span v-if="detail.uncountedCount > 0" class="diff-text">
              · 未盘 {{ detail.uncountedCount }}
            </span>
          </el-descriptions-item>
          <el-descriptions-item label="锁定时间">{{ dateTime(detail.lockedAt) }}</el-descriptions-item>
          <el-descriptions-item label="提交时间">{{ dateTime(detail.submittedAt) }}</el-descriptions-item>
          <el-descriptions-item label="审核人">{{ detail.reviewedBy || '-' }}</el-descriptions-item>
          <el-descriptions-item label="审核时间">{{ dateTime(detail.reviewedAt) }}</el-descriptions-item>
          <el-descriptions-item label="备注" :span="2">{{ detail.note || '-' }}</el-descriptions-item>
          <el-descriptions-item label="审核意见" :span="2">{{ detail.reviewNote || '-' }}</el-descriptions-item>
        </el-descriptions>

        <div class="detail-head">
          <h3>盘点明细</h3>
          <span class="hint">未盘项不会调账；勾选「已盘」并录入实盘箱数后才会参与审核</span>
          <span class="grow"></span>
          <el-button v-if="detail.status === 'locked'" size="small" plain @click="markAllCounted">
            全部按账面标记已盘
          </el-button>
        </div>

        <div class="dialog-hint">明细表较宽，可左右滑动查看右侧列</div>
        <el-table :data="detailItems" class="detail-table" size="small" max-height="360" scrollbar-always-on>
          <el-table-column v-if="detail.status === 'locked'" label="已盘" width="64" align="center">
            <template #default="{ row }">
              <el-checkbox v-model="row.checked" @change="onCheckChange(row)" />
            </template>
          </el-table-column>
          <el-table-column v-else label="盘点" width="72" align="center">
            <template #default="{ row }">
              <span class="pill" :class="row.counted === 1 ? 'ok' : 'mute'">
                {{ row.counted === 1 ? '已盘' : '未盘' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="批次号" width="160">
            <template #default="{ row }">
              <span class="mono">{{ row.batchNo }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="productName" label="品名" min-width="100" show-overflow-tooltip />
          <el-table-column prop="slotCode" label="系统库位" width="90" show-overflow-tooltip />
          <el-table-column prop="actualSlotCode" label="实盘库位" width="90" show-overflow-tooltip />
          <el-table-column prop="bookBoxes" label="账面箱数" width="90" align="right" />
          <el-table-column label="实盘箱数" width="140">
            <template #default="{ row }">
              <el-input-number
                v-if="detail?.status === 'locked'"
                v-model="row.actualBoxes"
                :min="0"
                :step="1"
                :precision="0"
                :disabled="!row.checked"
                size="small"
                controls-position="right"
                style="width: 110px"
              />
              <span v-else>{{ row.actualBoxes }}</span>
            </template>
          </el-table-column>
          <el-table-column label="差异箱数" width="90" align="right">
            <template #default="{ row }">
              <span :class="diffClass(row.actualBoxes - row.bookBoxes)">
                {{ row.actualBoxes - row.bookBoxes }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="账面体积" width="100" align="right">
            <template #default="{ row }">{{ measure(row.bookCbm) }}</template>
          </el-table-column>
          <el-table-column label="实盘体积" width="140">
            <template #default="{ row }">
              <el-input-number
                v-if="detail?.status === 'locked'"
                v-model="row.actualCbm"
                :min="0"
                :step="0.001"
                :precision="3"
                :disabled="!row.checked"
                size="small"
                controls-position="right"
                style="width: 110px"
              />
              <span v-else>{{ measure(row.actualCbm) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="差异体积" width="100" align="right">
            <template #default="{ row }">
              <span :class="diffClass(row.actualCbm - row.bookCbm)">
                {{ measure(row.actualCbm - row.bookCbm) }}
              </span>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无明细</b>该盘点单没有需要核对的批次</div>
          </template>
        </el-table>

        <template v-if="detail.adjustments.length > 0">
          <div class="detail-head">
            <h3>调账流水</h3>
            <span class="hint">审核通过时写入，记录调整前后与操作人</span>
          </div>
          <el-table :data="detail.adjustments" class="detail-table" size="small" max-height="240" scrollbar-always-on>
            <el-table-column label="批次号" width="160">
              <template #default="{ row }">
                <span class="mono">{{ row.batchNo }}</span>
              </template>
            </el-table-column>
            <el-table-column prop="slotCode" label="库位" width="80" />
            <el-table-column label="箱数 调整前→后" width="130" align="right">
              <template #default="{ row }">
                {{ row.beforeBoxes }} → <b>{{ row.afterBoxes }}</b>
              </template>
            </el-table-column>
            <el-table-column label="体积 调整前→后" width="160" align="right">
              <template #default="{ row }">
                {{ measure(row.beforeCbm) }} → <b>{{ measure(row.afterCbm) }}</b>
              </template>
            </el-table-column>
            <el-table-column label="重量 调整前→后" width="150" align="right">
              <template #default="{ row }">
                {{ measure(row.beforeWeightTon) }} → <b>{{ measure(row.afterWeightTon) }}</b>
              </template>
            </el-table-column>
            <el-table-column prop="reason" label="原因" min-width="150" show-overflow-tooltip />
            <el-table-column prop="operator" label="操作人" width="100" />
            <el-table-column label="调账时间" width="168">
              <template #default="{ row }">
                <span class="mono">{{ dateTime(row.createdAt) }}</span>
              </template>
            </el-table-column>
          </el-table>
        </template>
      </template>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="detailVisible = false">关闭</el-button>
          <el-button
            v-if="detail?.status === 'locked'"
            type="primary"
            :loading="submitting"
            @click="submitStocktakeAction"
          >
            提交盘点
          </el-button>
          <template v-if="detail?.status === 'submitted' && canReview">
            <el-button type="danger" plain :loading="rejecting" @click="reject">驳回</el-button>
            <el-button type="primary" :loading="approving" @click="approve">审核通过并调账</el-button>
          </template>
        </div>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import type { FormInstance, FormRules } from 'element-plus'
import {
  approveStocktake,
  createStocktake,
  getStocktake,
  listStocktakes,
  listWarehouses,
  rejectStocktake,
  submitStocktake,
  voidStocktake,
  type Stocktake,
  type StocktakeDetail,
  type StocktakeItem,
  type Warehouse
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { dateTime, errorMessage, measure, newRequestId } from '../utils/format'

interface EditableItem extends StocktakeItem {
  checked: boolean
}

const rows = ref<Stocktake[]>([])
const total = ref(0)
const pendingTotal = ref(0)
const page = ref(1)
const pageSize = ref(10)
const keyword = ref('')
const statusFilter = ref('')
const loading = ref(false)
const error = ref('')

const warehouses = ref<Warehouse[]>([])
const canReview = computed(() => hasPermission('stocktake:review'))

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
const detailItems = ref<EditableItem[]>([])
const submitting = ref(false)
const approving = ref(false)
const rejecting = ref(false)

const STATUS_LABELS: Record<string, string> = {
  locked: '盘点中',
  submitted: '待审核',
  approved: '已通过',
  rejected: '已驳回',
  // 兼容 0011 之前的历史数据
  finished: '待审核',
  void: '已作废'
}

function statusLabel(status: string): string {
  return STATUS_LABELS[status] ?? status
}

function statusClass(status: string): string {
  switch (status) {
    case 'locked':
      return 'wait'
    case 'submitted':
    case 'finished':
      return 'warning'
    case 'approved':
      return 'ok'
    case 'rejected':
      return 'danger'
    default:
      return 'mute'
  }
}

function canVoid(status: string): boolean {
  return status === 'locked' || status === 'submitted'
}

function diffClass(value: number): string {
  return Math.abs(value) < 0.001 ? '' : 'diff-text'
}

/** 差异带符号展示，正数补「+」便于一眼看出盘盈。 */
function signed(value: number): string {
  return value > 0 ? `+${value}` : `${value}`
}

function signedMeasure(value: number): string {
  const text = measure(value)
  return value > 0 ? `+${text}` : text
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listStocktakes({
      page: page.value,
      pageSize: pageSize.value,
      keyword: keyword.value.trim(),
      status: statusFilter.value || undefined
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

async function loadPendingTotal() {
  try {
    const result = await listStocktakes({ page: 1, pageSize: 1, status: 'submitted' })
    pendingTotal.value = result.total
  } catch {
    pendingTotal.value = 0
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
  statusFilter.value = ''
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
    await loadPendingTotal()
  } catch (e) {
    ElMessage.error(errorMessage(e, '创建盘点单失败'))
  } finally {
    creating.value = false
  }
}

function applyDetail(result: StocktakeDetail) {
  detail.value = result
  detailItems.value = result.items.map((item) => ({
    ...item,
    checked: item.counted === 1
  }))
}

async function openDetail(id: number) {
  detailVisible.value = true
  detailLoading.value = true
  detail.value = null
  detailItems.value = []
  try {
    applyDetail(await getStocktake(id))
  } catch (e) {
    ElMessage.error(errorMessage(e, '盘点详情加载失败'))
  } finally {
    detailLoading.value = false
  }
}

function onCheckChange(row: EditableItem) {
  if (row.checked) {
    row.actualBoxes = row.bookBoxes
    row.actualCbm = row.bookCbm
  }
}

function markAllCounted() {
  for (const row of detailItems.value) {
    row.checked = true
    row.actualBoxes = row.bookBoxes
    row.actualCbm = row.bookCbm
  }
}

async function submitStocktakeAction() {
  if (!detail.value) return
  const counted = detailItems.value.filter((item) => item.checked)
  const uncounted = detailItems.value.filter((item) => !item.checked)
  if (uncounted.length > 0) {
    const names = uncounted.slice(0, 8).map((item) => item.batchNo).join('、')
    const more = uncounted.length > 8 ? ` 等 ${uncounted.length} 项` : ''
    try {
      await ElMessageBox.confirm(
        `还有 ${uncounted.length} 项未盘：${names}${more}。未盘项不会调账，确认按账面保留并提交？`,
        '存在未盘项',
        { type: 'warning', confirmButtonText: '确认提交', cancelButtonText: '继续盘点' }
      )
    } catch {
      return
    }
  } else if (counted.length === 0) {
    try {
      await ElMessageBox.confirm('本次没有录入任何实盘数，提交后全部明细视为未盘。确认提交？', '提示', {
        type: 'warning',
        confirmButtonText: '确认提交',
        cancelButtonText: '取消'
      })
    } catch {
      return
    }
  }
  submitting.value = true
  try {
    const items = counted.map((item) => ({
      batchId: item.batchId,
      actualBoxes: item.actualBoxes,
      actualCbm: item.actualCbm
    }))
    applyDetail(await submitStocktake(detail.value.id, items, uncounted.length > 0))
    ElMessage.success('已提交，待管理员审核；审核通过后才调整库存')
    await load()
    await loadPendingTotal()
  } catch (e) {
    ElMessage.error(errorMessage(e, '提交盘点失败'))
  } finally {
    submitting.value = false
  }
}

async function approve() {
  if (!detail.value) return
  let note = ''
  try {
    const result = await ElMessageBox.prompt(
      `审核通过将按差异调整批次余量与库位占用，并写入调账流水。可填写原因（选填）。`,
      `审核通过「${detail.value.stocktakeNo}」`,
      {
        type: 'warning',
        confirmButtonText: '审核通过',
        cancelButtonText: '取消',
        inputPlaceholder: '审核意见，留空按盘盈/盘亏自动生成'
      }
    )
    note = result.value ?? ''
  } catch {
    return
  }
  approving.value = true
  try {
    applyDetail(await approveStocktake(detail.value.id, note))
    ElMessage.success('已通过，库存已按差异调整')
    await load()
    await loadPendingTotal()
  } catch (e) {
    ElMessage.error(errorMessage(e, '审核失败'))
  } finally {
    approving.value = false
  }
}

async function reject() {
  if (!detail.value) return
  let note = ''
  try {
    const result = await ElMessageBox.prompt('驳回必须填写原因，库存与库位不会变动。', '驳回盘点单', {
      type: 'warning',
      confirmButtonText: '驳回',
      cancelButtonText: '取消',
      inputPlaceholder: '驳回原因',
      inputValidator: (value: string) => (value && value.trim() ? true : '请填写驳回原因')
    })
    note = result.value ?? ''
  } catch {
    return
  }
  rejecting.value = true
  try {
    applyDetail(await rejectStocktake(detail.value.id, note.trim()))
    ElMessage.success('已驳回，库存未变动')
    await load()
    await loadPendingTotal()
  } catch (e) {
    ElMessage.error(errorMessage(e, '驳回失败'))
  } finally {
    rejecting.value = false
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
    await loadPendingTotal()
  } catch (e) {
    ElMessage.error(errorMessage(e, '作废失败'))
  }
}

onMounted(() => {
  void loadWarehouseOptions()
  void load()
  void loadPendingTotal()
})
</script>

<style scoped>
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
