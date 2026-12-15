<template>
  <div>
    <div class="toolbar">
      <el-date-picker
        v-model="month"
        type="month"
        value-format="YYYY-MM"
        placeholder="选择月份"
        style="width: 150px"
      />
      <el-button type="primary" plain @click="loadRecon">查询</el-button>
      <span class="grow" />
      <span class="note">共 {{ reconRows.length }} 位客户 · 按月结算</span>
      <el-button v-if="canWrite" type="primary" @click="openCreate">代开杂费</el-button>
    </div>

    <el-alert
      v-if="reconError"
      :title="reconError"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" plain class="retry-button" @click="loadRecon">重试</el-button>
    </el-alert>

    <div class="kpis">
      <div class="kpi">
        <div class="lb">出库客户</div>
        <div class="val">{{ reconTotals.customers }}<small>家</small></div>
        <div class="sub">{{ month }} · 按客户汇总</div>
      </div>
      <div class="kpi">
        <div class="lb">系统仓租</div>
        <div class="val">{{ money(reconTotals.outboundRent) }}<small>元</small></div>
        <div class="sub">出库时按计费方案锁定</div>
      </div>
      <div class="kpi">
        <div class="lb">结算金额</div>
        <div class="val">{{ money(reconTotals.total) }}<small>元</small></div>
        <div class="sub">含杂费合计与在库预估</div>
      </div>
      <div class="kpi">
        <div class="lb">未收金额</div>
        <div class="val">{{ money(reconTotals.feeUnpaid) }}<small>元</small></div>
        <div class="sub">{{ reconTotals.feeUnpaid > 0 ? '存在未收杂费，需跟进收款' : '应收杂费已全部结清' }}</div>
      </div>
      <div class="kpi">
        <div class="lb">应付未付</div>
        <div class="val">{{ money(reconTotals.feePayableUnpaid) }}<small>元</small></div>
        <div class="sub">应付供应商 / 外协费用</div>
      </div>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>按客户汇总</h2>
        <span class="hint">{{ month }} · 仓租于出库时锁定，占比按结算金额</span>
      </div>
      <div class="card-b flush">
        <el-table v-loading="reconLoading" :data="reconRows">
          <el-table-column prop="customerName" label="客户" min-width="160" show-overflow-tooltip>
            <template #default="{ row }"><b>{{ row.customerName }}</b></template>
          </el-table-column>
          <el-table-column prop="outboundRent" label="系统仓租" width="130" align="right">
            <template #default="{ row }">{{ money(row.outboundRent) }}</template>
          </el-table-column>
          <el-table-column prop="feeTotal" label="杂费合计" width="120" align="right">
            <template #default="{ row }">{{ money(row.feeTotal) }}</template>
          </el-table-column>
          <el-table-column prop="feeUnpaid" label="应收未收" width="120" align="right">
            <template #default="{ row }">
              <b v-if="row.feeUnpaid > 0" class="unpaid-text">{{ money(row.feeUnpaid) }}</b>
              <span v-else class="muted">已收清</span>
            </template>
          </el-table-column>
          <el-table-column prop="feePayableUnpaid" label="应付未付" width="120" align="right">
            <template #default="{ row }">
              <b v-if="row.feePayableUnpaid > 0" class="unpaid-text">{{ money(row.feePayableUnpaid) }}</b>
              <span v-else class="muted">已付清</span>
            </template>
          </el-table-column>
          <el-table-column prop="pendingRent" label="在库预估" width="120" align="right">
            <template #default="{ row }">{{ money(row.pendingRent) }}</template>
          </el-table-column>
          <el-table-column prop="total" label="结算金额" width="130" align="right">
            <template #default="{ row }"><span class="amount">{{ money(row.total) }}</span></template>
          </el-table-column>
          <el-table-column label="占比" width="170">
            <template #default="{ row }">
              <div class="bar-cell">
                <div class="bar-track">
                  <div
                    class="bar-fill"
                    :style="{ width: (reconTotals.max ? Math.round(row.total / reconTotals.max * 100) : 0) + '%' }"
                  />
                </div>
                <span>{{ reconTotals.total ? Math.round(row.total / reconTotals.total * 100) : 0 }}%</span>
              </div>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>该月没有对账数据</b>换个月份再看看</div>
          </template>
        </el-table>
      </div>
    </div>

    <el-alert
      v-if="feeError"
      :title="feeError"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" plain class="retry-button" @click="loadFees">重试</el-button>
    </el-alert>

    <div class="card">
      <div class="card-h">
        <h2>杂费台账</h2>
        <span class="hint">共 {{ feeTotalCount }} 笔 · 入库 / 出库 / 其他杂费</span>
      </div>
      <div class="card-b">
        <div class="filters" style="margin-bottom: 0">
          <el-select v-model="feeFilters.customerId" placeholder="全部客户" clearable filterable style="width: 180px">
            <el-option v-for="item in customers" :key="item.id" :label="item.name" :value="item.id" />
          </el-select>
          <el-date-picker
            v-model="feeFilters.month"
            type="month"
            value-format="YYYY-MM"
            placeholder="全部月份"
            clearable
            style="width: 150px"
          />
          <el-select v-model="feeFilters.paid" placeholder="全部收费状态" clearable style="width: 140px">
            <el-option label="未结清" :value="0" />
            <el-option label="已结清" :value="1" />
          </el-select>
          <el-select v-model="feeFilters.direction" placeholder="全部方向" clearable style="width: 120px">
            <el-option label="应收" value="receivable" />
            <el-option label="应付" value="payable" />
          </el-select>
          <el-input
            v-model="feeFilters.keyword"
            placeholder="单号 / 项目 / 备注"
            clearable
            style="width: 200px"
            @keyup.enter="onFeeSearch"
            @clear="onFeeSearch"
          />
          <el-button type="primary" plain @click="onFeeSearch">查询</el-button>
          <el-button @click="onFeeReset">重置</el-button>
        </div>
      </div>
      <div class="card-b flush">
        <el-table v-loading="feeLoading" :data="fees" size="small">
          <el-table-column prop="feeNo" label="单号" width="158" class-name="mono" />
          <el-table-column prop="customerName" label="客户" min-width="112" show-overflow-tooltip />
          <el-table-column label="类别" width="82">
            <template #default="{ row }">
              <span
                class="pill"
                :class="row.category === 'in' ? 'info' : row.category === 'out' ? 'ok' : 'mute'"
              >
                {{ categoryLabel(row.category) }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="方向" width="72">
            <template #default="{ row }">
              <span class="pill" :class="row.direction === 'payable' ? 'wait' : 'info'">
                {{ row.direction === 'payable' ? '应付' : '应收' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column prop="supplier" label="供应商" min-width="110" show-overflow-tooltip />
          <el-table-column prop="item" label="费用项目" min-width="122" show-overflow-tooltip />
          <el-table-column label="金额 / 已核销" width="128" align="right">
            <template #default="{ row }">
              <span class="amount">{{ money(row.amount) }}</span>
              <span v-if="row.paidAmount > 0" class="muted"> / {{ money(row.paidAmount) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="状态" width="88">
            <template #default="{ row }">
              <span class="pill" :class="row.paid === 1 ? 'ok' : row.paidAmount > 0 ? 'wait' : 'mute'">
                {{ row.paid === 1 ? '已结清' : row.paidAmount > 0 ? '部分' : '未结' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column prop="feeDate" label="费用日期" width="106" class-name="mono" />
          <el-table-column prop="note" label="备注" min-width="118" show-overflow-tooltip />
          <el-table-column label="结算单号" width="118">
            <template #default="{ row }">{{ row.settleRef || '—' }}</template>
          </el-table-column>
          <el-table-column v-if="canWrite" label="操作" width="220" fixed="right">
            <template #default="{ row }">
              <el-button v-if="row.paid === 0" link type="primary" @click="openSettle(row)">
                核销
              </el-button>
              <el-button v-if="row.paid === 0" link type="success" @click="markPaid(row)">
                整笔已收/已付
              </el-button>
              <el-button link type="primary" @click="openAdjust(row)">一口价</el-button>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无杂费记录</b>调整筛选后再看</div>
          </template>
        </el-table>
      </div>
      <div class="pager">
        <el-pagination
          layout="total, sizes, prev, pager, next"
          :total="feeTotalCount"
          :current-page="feePage"
          :page-size="feePageSize"
          :page-sizes="[10, 20, 50, 100]"
          @current-change="onFeePageChange"
          @size-change="onFeeSizeChange"
        />
      </div>
    </div>

    <el-dialog v-model="createVisible" title="新增杂费" width="540px" :close-on-click-modal="false">
      <el-form ref="createFormRef" :model="createForm" :rules="createRules" label-width="90px">
        <el-form-item label="客户" prop="customerId">
          <el-select v-model="createForm.customerId" placeholder="请选择客户" filterable style="width: 100%">
            <el-option
              v-for="item in customers"
              :key="item.id"
              :label="`${item.code} · ${item.name}`"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="类别" prop="category">
          <el-select v-model="createForm.category" style="width: 100%">
            <el-option label="入库杂费" value="in" />
            <el-option label="出库杂费" value="out" />
            <el-option label="其他" value="other" />
          </el-select>
        </el-form-item>
        <el-form-item label="方向" prop="direction">
          <el-radio-group v-model="createForm.direction">
            <el-radio value="receivable">应收（向客户收）</el-radio>
            <el-radio value="payable">应付（付供应商）</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item v-if="createForm.direction === 'payable'" label="供应商">
          <el-input v-model="createForm.supplier" placeholder="请输入供应商名称" maxlength="64" />
        </el-form-item>
        <el-form-item label="费用项目" prop="item">
          <el-input v-model="createForm.item" placeholder="如 装卸费" maxlength="64" />
        </el-form-item>
        <el-form-item label="金额" prop="amount">
          <el-input-number v-model="createForm.amount" :min="0" :precision="2" :step="10" />
        </el-form-item>
        <el-form-item label="费用日期" prop="feeDate">
          <el-date-picker
            v-model="createForm.feeDate"
            type="date"
            value-format="YYYY-MM-DD"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item label="备注">
          <el-input v-model="createForm.note" type="textarea" :rows="2" maxlength="128" show-word-limit />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="createVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitCreate">保存</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog v-model="settleVisible" title="按金额核销 / 付款" width="480px" :close-on-click-modal="false">
      <el-form ref="settleFormRef" :model="settleForm" :rules="settleRules" label-width="100px">
        <el-form-item label="杂费单号">
          <span class="mono">{{ settlingFee?.feeNo }}</span>
        </el-form-item>
        <el-form-item label="未结金额">
          <span class="amount">{{ money(settlingFee ? settlingFee.amount - settlingFee.paidAmount : 0) }} 元</span>
        </el-form-item>
        <el-form-item label="本次金额" prop="amount">
          <el-input-number v-model="settleForm.amount" :min="0.01" :precision="2" :step="10" style="width: 100%" />
        </el-form-item>
        <el-form-item label="备注">
          <el-input v-model="settleForm.note" placeholder="选填，如 收款流水号" maxlength="128" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="settleVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitSettle">确认核销</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog v-model="adjustVisible" title="一口价调整" width="480px" :close-on-click-modal="false">
      <el-form ref="adjustFormRef" :model="adjustForm" :rules="adjustRules" label-width="90px">
        <el-form-item label="杂费单号">
          <span class="mono">{{ adjustingFee?.feeNo }}</span>
        </el-form-item>
        <el-form-item label="调整金额" prop="amount">
          <el-input-number v-model="adjustForm.amount" :min="0" :precision="2" :step="10" />
        </el-form-item>
        <el-form-item label="调整原因" prop="reason">
          <el-input v-model="adjustForm.reason" placeholder="请填写调整原因" maxlength="128" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="adjustVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitAdjust">确认调整</el-button>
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
  adjustFee,
  createFee,
  getReconSummary,
  listCustomers,
  listFees,
  settleFee,
  updateFee,
  type Customer,
  type Fee,
  type FeeInput,
  type ReconCustomer
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage, money, monthText, newRequestId, todayText } from '../utils/format'

const canWrite = computed(() => hasPermission('recon:write'))

const month = ref(monthText())
const reconRows = ref<ReconCustomer[]>([])
const reconLoading = ref(false)
const reconError = ref('')

// 仅用于 KPI 与占比条的展示合计，数据口径与表格一致
const reconTotals = computed(() => {
  const rows = reconRows.value
  return {
    customers: rows.length,
    outboundRent: rows.reduce((sum, row) => sum + row.outboundRent, 0),
    feeTotal: rows.reduce((sum, row) => sum + row.feeTotal, 0),
    feeUnpaid: rows.reduce((sum, row) => sum + row.feeUnpaid, 0),
    feePayableUnpaid: rows.reduce((sum, row) => sum + row.feePayableUnpaid, 0),
    pendingRent: rows.reduce((sum, row) => sum + row.pendingRent, 0),
    total: rows.reduce((sum, row) => sum + row.total, 0),
    max: Math.max(0, ...rows.map((row) => row.total))
  }
})

const customers = ref<Customer[]>([])

const fees = ref<Fee[]>([])
const feeTotalCount = ref(0)
const feePage = ref(1)
const feePageSize = ref(10)
const feeLoading = ref(false)
const feeError = ref('')
const feeFilters = reactive<{
  customerId: number | undefined
  month: string
  paid: number | undefined
  direction: string
  keyword: string
}>({
  customerId: undefined,
  month: '',
  paid: undefined,
  direction: '',
  keyword: ''
})

const createVisible = ref(false)
const submitting = ref(false)
const createRequestId = ref(newRequestId())
const createFormRef = ref<FormInstance>()
const createForm = reactive<FeeInput>({
  customerId: 0,
  category: 'other',
  item: '',
  amount: 0,
  direction: 'receivable',
  supplier: '',
  feeDate: todayText(),
  note: ''
})
const createRules: FormRules = {
  customerId: [{ required: true, message: '请选择客户', trigger: 'change' }],
  category: [{ required: true, message: '请选择类别', trigger: 'change' }],
  item: [{ required: true, message: '请输入费用项目', trigger: 'blur' }],
  amount: [{ required: true, message: '请输入金额', trigger: 'blur' }],
  feeDate: [{ required: true, message: '请选择费用日期', trigger: 'change' }]
}

const settleVisible = ref(false)
const settlingFee = ref<Fee | null>(null)
const settleFormRef = ref<FormInstance>()
const settleRequestId = ref(newRequestId())
const settleForm = reactive({ amount: 0, note: '' })
const settleRules: FormRules = {
  amount: [{ required: true, message: '请输入本次核销金额', trigger: 'blur' }]
}

const adjustVisible = ref(false)
const adjustingFee = ref<Fee | null>(null)
const adjustFormRef = ref<FormInstance>()
const adjustForm = reactive({ amount: 0, reason: '' })
const adjustRules: FormRules = {
  amount: [{ required: true, message: '请输入调整金额', trigger: 'blur' }],
  reason: [{ required: true, message: '请填写调整原因', trigger: 'blur' }]
}

function categoryLabel(category: string): string {
  switch (category) {
    case 'in':
      return '入库'
    case 'out':
      return '出库'
    default:
      return '其他'
  }
}

function reconSummaryMethod({ columns, data }: { columns: { property?: string }[]; data: ReconCustomer[] }) {
  return columns.map((column, index) => {
    if (index === 0) return '合计'
    const total = data.reduce((sum, row) => {
      switch (column.property) {
        case 'outboundRent':
          return sum + row.outboundRent
        case 'feeTotal':
          return sum + row.feeTotal
        case 'feeUnpaid':
          return sum + row.feeUnpaid
        case 'pendingRent':
          return sum + row.pendingRent
        case 'total':
          return sum + row.total
        default:
          return sum
      }
    }, 0)
    return money(total)
  })
}

async function loadRecon() {
  reconLoading.value = true
  reconError.value = ''
  try {
    const result = await getReconSummary(month.value)
    reconRows.value = result.customers
  } catch (e) {
    reconRows.value = []
    reconError.value = errorMessage(e, '对账汇总加载失败')
    ElMessage.error(reconError.value)
  } finally {
    reconLoading.value = false
  }
}

async function loadFees() {
  feeLoading.value = true
  feeError.value = ''
  try {
    const result = await listFees({
      page: feePage.value,
      pageSize: feePageSize.value,
      customerId: feeFilters.customerId,
      month: feeFilters.month,
      paid: feeFilters.paid,
      direction: feeFilters.direction || undefined,
      keyword: feeFilters.keyword.trim()
    })
    fees.value = result.items
    feeTotalCount.value = result.total
  } catch (e) {
    fees.value = []
    feeTotalCount.value = 0
    feeError.value = errorMessage(e, '杂费台账加载失败')
    ElMessage.error(feeError.value)
  } finally {
    feeLoading.value = false
  }
}

async function loadCustomers() {
  try {
    const result = await listCustomers({ page: 1, pageSize: 100 })
    customers.value = result.items
  } catch (e) {
    ElMessage.error(errorMessage(e, '客户下拉加载失败'))
  }
}

function onFeeSearch() {
  feePage.value = 1
  void loadFees()
}

function onFeeReset() {
  feeFilters.customerId = undefined
  feeFilters.month = ''
  feeFilters.paid = undefined
  feeFilters.direction = ''
  feeFilters.keyword = ''
  feePage.value = 1
  void loadFees()
}

function onFeePageChange(value: number) {
  feePage.value = value
  void loadFees()
}

function onFeeSizeChange(value: number) {
  feePageSize.value = value
  feePage.value = 1
  void loadFees()
}

function openCreate() {
  createForm.customerId = customers.value[0]?.id ?? 0
  createForm.category = 'other'
  createForm.item = ''
  createForm.amount = 0
  createForm.direction = 'receivable'
  createForm.supplier = ''
  createForm.feeDate = todayText()
  createForm.note = ''
  createRequestId.value = newRequestId()
  createFormRef.value?.clearValidate()
  createVisible.value = true
}

async function submitCreate() {
  if (!createFormRef.value) return
  const valid = await createFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    const fee = await createFee({ ...createForm, clientRequestId: createRequestId.value })
    ElMessage.success(`杂费 ${fee.feeNo} 已创建`)
    createVisible.value = false
    await Promise.all([loadFees(), loadRecon()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '杂费创建失败'))
  } finally {
    submitting.value = false
  }
}

async function markPaid(row: Fee) {
  const action = row.direction === 'payable' ? '已付' : '已收'
  try {
    await ElMessageBox.confirm(`确认将杂费「${row.feeNo}」整笔标记为${action}？`, `标记${action}`, {
      type: 'warning',
      confirmButtonText: '确认',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }
  try {
    await updateFee(row.id, { paid: true })
    ElMessage.success(`已标记为${action}`)
    await Promise.all([loadFees(), loadRecon()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '标记失败'))
  }
}

function openSettle(row: Fee) {
  settlingFee.value = row
  settleForm.amount = Math.max(0.01, Math.round((row.amount - row.paidAmount) * 100) / 100)
  settleForm.note = ''
  settleRequestId.value = newRequestId()
  settleFormRef.value?.clearValidate()
  settleVisible.value = true
}

async function submitSettle() {
  if (!settleFormRef.value || !settlingFee.value) return
  const valid = await settleFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    const fee = await settleFee(settlingFee.value.id, {
      amount: settleForm.amount,
      note: settleForm.note,
      clientRequestId: settleRequestId.value
    })
    ElMessage.success(
      fee.paid === 1
        ? `杂费 ${fee.feeNo} 已结清`
        : `已核销 ${money(settleForm.amount)} 元，剩余 ${money(fee.amount - fee.paidAmount)} 元`
    )
    settleVisible.value = false
    await Promise.all([loadFees(), loadRecon()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '核销失败'))
  } finally {
    submitting.value = false
  }
}

function openAdjust(row: Fee) {
  adjustingFee.value = row
  adjustForm.amount = row.amount
  adjustForm.reason = ''
  adjustFormRef.value?.clearValidate()
  adjustVisible.value = true
}

async function submitAdjust() {
  if (!adjustFormRef.value || !adjustingFee.value) return
  const valid = await adjustFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    await adjustFee(adjustingFee.value.id, { ...adjustForm })
    ElMessage.success('金额已调整')
    adjustVisible.value = false
    await Promise.all([loadFees(), loadRecon()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '调整失败'))
  } finally {
    submitting.value = false
  }
}

onMounted(() => {
  void loadCustomers()
  void loadRecon()
  void loadFees()
})
</script>

<style scoped>
.unpaid-text {
  color: var(--danger);
  font-weight: 600;
}
</style>
