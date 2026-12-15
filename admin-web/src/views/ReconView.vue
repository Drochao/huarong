<template>
  <div>
    <div class="page-head">
      <div>
        <h1>对账与杂费</h1>
        <p class="muted">按月查看各客户出库仓租、杂费与在库预估租金，并维护杂费台账。</p>
      </div>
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

    <el-card shadow="never" class="panel-card">
      <template #header>
        <div class="section-title">
          <span>对账汇总</span>
          <div class="filters" style="margin-bottom: 0">
            <el-date-picker
              v-model="month"
              type="month"
              value-format="YYYY-MM"
              placeholder="选择月份"
              style="width: 150px"
            />
            <el-button type="primary" plain @click="loadRecon">查询</el-button>
          </div>
        </div>
      </template>

      <el-table v-loading="reconLoading" :data="reconRows" border stripe show-summary :summary-method="reconSummaryMethod">
        <el-table-column prop="customerName" label="客户" min-width="150" show-overflow-tooltip />
        <el-table-column prop="outboundRent" label="出库仓租" width="130" align="right">
          <template #default="{ row }">{{ money(row.outboundRent) }}</template>
        </el-table-column>
        <el-table-column prop="feeTotal" label="杂费合计" width="130" align="right">
          <template #default="{ row }">{{ money(row.feeTotal) }}</template>
        </el-table-column>
        <el-table-column prop="feeUnpaid" label="未收杂费" width="130" align="right">
          <template #default="{ row }">
            <span :class="row.feeUnpaid > 0 ? 'unpaid-text' : ''">{{ money(row.feeUnpaid) }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="pendingRent" label="在库预估" width="130" align="right">
          <template #default="{ row }">{{ money(row.pendingRent) }}</template>
        </el-table-column>
        <el-table-column prop="total" label="合计" width="140" align="right">
          <template #default="{ row }">
            <span class="amount">{{ money(row.total) }}</span>
          </template>
        </el-table-column>
        <template #empty>
          <el-empty description="该月份没有对账数据" />
        </template>
      </el-table>
    </el-card>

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

    <el-card shadow="never" class="panel-card">
      <template #header>
        <div class="section-title">
          <span>
            杂费台账
            <span class="muted">· 共 {{ feeTotalCount }} 笔</span>
          </span>
          <el-button v-if="canWrite" type="primary" size="small" @click="openCreate">新增杂费</el-button>
        </div>
      </template>

      <div class="filters">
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
          <el-option label="未收" :value="0" />
          <el-option label="已收" :value="1" />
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

      <el-table v-loading="feeLoading" :data="fees" border stripe size="small">
        <el-table-column prop="feeNo" label="单号" width="165" />
        <el-table-column prop="customerName" label="客户" min-width="130" show-overflow-tooltip />
        <el-table-column label="类别" width="90">
          <template #default="{ row }">{{ categoryLabel(row.category) }}</template>
        </el-table-column>
        <el-table-column prop="item" label="费用项目" min-width="140" show-overflow-tooltip />
        <el-table-column label="金额" width="110" align="right">
          <template #default="{ row }">{{ money(row.amount) }}</template>
        </el-table-column>
        <el-table-column label="收费状态" width="95">
          <template #default="{ row }">
            <el-tag :type="row.paid === 1 ? 'success' : 'warning'" size="small" effect="plain">
              {{ row.paid === 1 ? '已收' : '未收' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="feeDate" label="费用日期" width="115" />
        <el-table-column prop="note" label="备注" min-width="150" show-overflow-tooltip />
        <el-table-column label="结算单号" width="150">
          <template #default="{ row }">{{ row.settleRef || '-' }}</template>
        </el-table-column>
        <el-table-column v-if="canWrite" label="操作" width="150" fixed="right">
          <template #default="{ row }">
            <el-button
              v-if="row.paid === 0"
              link
              type="success"
              @click="markPaid(row)"
            >
              标记已收
            </el-button>
            <el-button link type="primary" @click="openAdjust(row)">一口价</el-button>
          </template>
        </el-table-column>
        <template #empty>
          <el-empty description="暂无杂费记录" />
        </template>
      </el-table>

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
    </el-card>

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
  updateFee,
  type Customer,
  type Fee,
  type FeeInput,
  type ReconCustomer
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage, money, monthText, todayText } from '../utils/format'

const canWrite = computed(() => hasPermission('recon:write'))

const month = ref(monthText())
const reconRows = ref<ReconCustomer[]>([])
const reconLoading = ref(false)
const reconError = ref('')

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
  keyword: string
}>({
  customerId: undefined,
  month: '',
  paid: undefined,
  keyword: ''
})

const createVisible = ref(false)
const submitting = ref(false)
const createFormRef = ref<FormInstance>()
const createForm = reactive<FeeInput>({
  customerId: 0,
  category: 'other',
  item: '',
  amount: 0,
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
  createForm.feeDate = todayText()
  createForm.note = ''
  createFormRef.value?.clearValidate()
  createVisible.value = true
}

async function submitCreate() {
  if (!createFormRef.value) return
  const valid = await createFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    const fee = await createFee({ ...createForm })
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
  try {
    await ElMessageBox.confirm(`确认将杂费「${row.feeNo}」标记为已收？`, '标记已收', {
      type: 'warning',
      confirmButtonText: '确认',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }
  try {
    await updateFee(row.id, { paid: true })
    ElMessage.success('已标记为已收')
    await Promise.all([loadFees(), loadRecon()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '标记失败'))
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
  color: #d97706;
  font-weight: 600;
}
</style>
