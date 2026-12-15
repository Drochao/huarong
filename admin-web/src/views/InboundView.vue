<template>
  <div>
    <div class="toolbar">
      <span class="note">按客户、品名、仓库登记入库批次，库位可留空由系统按容量自动推荐。</span>
      <span class="grow"></span>
      <span class="note">第 {{ step + 1 }} 步 / 共 3 步</span>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>新建入库</h2>
        <span class="hint">提交后生成批次号并占用库位容量</span>
      </div>
      <div class="card-b">
        <el-steps :active="step" finish-status="success" align-center>
          <el-step title="选择客户与品名" />
          <el-step title="库位与货物信息" />
          <el-step title="确认并提交" />
        </el-steps>

        <el-form
          ref="formRef"
          :model="form"
          :rules="rules"
          label-width="110px"
          class="step-panel"
          style="max-width: 720px"
        >
          <div v-show="step === 0">
            <el-form-item label="客户" prop="customerId">
              <el-select
                v-model="form.customerId"
                placeholder="请选择客户"
                filterable
                style="width: 100%"
                :loading="optionsLoading"
              >
                <el-option
                  v-for="item in activeCustomers"
                  :key="item.id"
                  :label="`${item.code} · ${item.name}`"
                  :value="item.id"
                />
              </el-select>
            </el-form-item>
            <el-form-item label="品名" prop="productId">
              <el-select
                v-model="form.productId"
                placeholder="请选择品名"
                filterable
                style="width: 100%"
                :loading="optionsLoading"
              >
                <el-option
                  v-for="item in activeProducts"
                  :key="item.id"
                  :label="`${item.code} · ${item.name}${item.spec ? `（${item.spec}）` : ''}`"
                  :value="item.id"
                />
              </el-select>
              <span v-if="selectedProduct" class="form-tip">
                密度 {{ measure(selectedProduct.density) }} 吨/m³，默认计费 {{ billingLabel(selectedProduct.billingUnit) }}
              </span>
            </el-form-item>
            <el-form-item label="仓库" prop="warehouseId">
              <el-select
                v-model="form.warehouseId"
                placeholder="请选择仓库"
                filterable
                style="width: 100%"
                :loading="optionsLoading"
                @change="onWarehouseChange"
              >
                <el-option
                  v-for="item in activeWarehouses"
                  :key="item.id"
                  :label="`${item.code} · ${item.name}`"
                  :value="item.id"
                />
              </el-select>
            </el-form-item>
          </div>

          <div v-show="step === 1">
            <el-form-item label="库位">
              <el-select
                v-model="form.slotId"
                placeholder="留空由系统自动推荐库位"
                clearable
                filterable
                style="width: 100%"
                :loading="slotLoading"
                :disabled="!form.warehouseId"
              >
                <el-option
                  v-for="item in slots"
                  :key="item.id"
                  :label="`${item.code} · 余 ${measure(item.capacityCbm - item.usedCbm)} m³`"
                  :value="item.id"
                />
              </el-select>
              <span class="form-tip">不选择库位时，系统按「可容纳且剩余容量最小」自动推荐。</span>
              <div v-if="slotOverflow" class="form-tip" style="color: var(--danger)">
                {{ slotOverflow }}；仍可提交，单据将标记「超限」。
              </div>
            </el-form-item>
            <el-form-item label="柜号">
              <el-input v-model="form.containerNo" placeholder="选填" maxlength="64" />
            </el-form-item>
            <el-form-item label="唛头档案">
              <el-select
                v-model="form.markId"
                placeholder="选填，选择后带出短码与柜号"
                clearable
                filterable
                style="width: 100%"
                @change="onMarkChange"
              >
                <el-option
                  v-for="item in customerMarks"
                  :key="item.id"
                  :label="`${item.shortCode} · ${item.markText}`"
                  :value="item.id"
                />
              </el-select>
            </el-form-item>
            <el-form-item label="唛头短码">
              <el-input v-model="form.markNo" placeholder="选填，可手工填写" maxlength="64" />
            </el-form-item>
            <el-form-item label="箱数" prop="boxes">
              <el-input-number v-model="form.boxes" :min="1" :step="1" :precision="0" />
            </el-form-item>
            <el-form-item label="体积（m³）" prop="volumeCbm">
              <el-input-number v-model="form.volumeCbm" :min="0.001" :step="1" :precision="3" />
            </el-form-item>
            <el-form-item label="重量（吨）">
              <el-input-number v-model="form.weightTon" :min="0" :step="0.1" :precision="3" />
              <span class="form-tip">
                留空按 体积 × 密度 自动计算
                <template v-if="autoWeight !== null">，预计 {{ measure(autoWeight) }} 吨</template>
              </span>
            </el-form-item>
            <el-form-item label="入库日期">
              <el-date-picker
                v-model="form.inboundAt"
                type="date"
                value-format="YYYY-MM-DD"
                placeholder="默认今天"
                style="width: 100%"
              />
            </el-form-item>
          </div>

          <div v-show="step === 2">
            <el-descriptions :column="2" border>
              <el-descriptions-item label="客户">{{ selectedCustomerLabel }}</el-descriptions-item>
              <el-descriptions-item label="品名">{{ selectedProductLabel }}</el-descriptions-item>
              <el-descriptions-item label="仓库">{{ selectedWarehouseLabel }}</el-descriptions-item>
              <el-descriptions-item label="库位">{{ selectedSlotLabel }}</el-descriptions-item>
              <el-descriptions-item label="柜号">{{ form.containerNo || '-' }}</el-descriptions-item>
              <el-descriptions-item label="唛头">{{ form.markNo || '-' }}</el-descriptions-item>
              <el-descriptions-item label="箱数">{{ form.boxes }}</el-descriptions-item>
              <el-descriptions-item label="体积">{{ measure(form.volumeCbm) }} m³</el-descriptions-item>
              <el-descriptions-item label="重量">
                {{ measure(form.weightTon ?? autoWeight) }} 吨
                <span v-if="form.weightTon === undefined" class="muted">（自动计算）</span>
              </el-descriptions-item>
              <el-descriptions-item label="入库日期">{{ form.inboundAt || '今天' }}</el-descriptions-item>
            </el-descriptions>
          </div>
        </el-form>

        <div class="step-actions">
          <el-button v-if="step > 0" @click="step -= 1">上一步</el-button>
          <el-button v-if="step < 2" type="primary" @click="nextStep">下一步</el-button>
          <el-button v-if="step === 2" type="primary" :loading="submitting" @click="submit">提交入库</el-button>
          <el-button v-if="step === 2" @click="resetForm">重新填写</el-button>
        </div>
      </div>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>最近入库批次</h2>
        <span class="hint">按入库时间倒序</span>
        <span class="grow"></span>
        <span class="hint">共 {{ total }} 条</span>
      </div>

      <div v-if="listError" class="card-b" style="padding-bottom: 0">
        <el-alert
          :title="listError"
          type="error"
          :closable="false"
          show-icon
          style="margin-bottom: 0"
        >
          <el-button size="small" plain class="retry-button" @click="loadList">重试</el-button>
        </el-alert>
      </div>

      <div class="card-b flush">
        <el-table v-loading="listLoading" :data="rows" size="small">
          <el-table-column label="批次号" width="170">
            <template #default="{ row }">
              <span class="mono">{{ row.batchNo }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="customerName" label="客户" min-width="130" show-overflow-tooltip />
          <el-table-column prop="productName" label="品名" min-width="110" show-overflow-tooltip />
          <el-table-column label="仓库/库位" min-width="130">
            <template #default="{ row }">
              <span class="wh-tag">{{ row.warehouseCode }}</span>
              <span class="mono">{{ row.slotCode }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="containerNo" label="柜号" min-width="120" show-overflow-tooltip />
          <el-table-column label="箱数" width="90" align="right">
            <template #default="{ row }">
              {{ row.remainingBoxes }} / {{ row.boxes }}
            </template>
          </el-table-column>
          <el-table-column label="体积" width="110" align="right">
            <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
          </el-table-column>
          <el-table-column label="重量" width="110" align="right">
            <template #default="{ row }">{{ measure(row.weightTon) }}</template>
          </el-table-column>
          <el-table-column label="状态" width="90">
            <template #default="{ row }">
              <span
                class="pill"
                :class="row.status === 'confirmed' ? 'ok' : row.status === 'void' ? 'mute' : 'wait'"
              >
                {{ statusLabel(row.status) }}
              </span>
              <span v-if="row.slotOver === 1" class="pill bad" style="margin-left: 4px">超限</span>
            </template>
          </el-table-column>
          <el-table-column label="入库日期" width="120">
            <template #default="{ row }">
              <span class="mono">{{ row.inboundAt }}</span>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无入库记录</b>提交入库后在此查看最近批次</div>
          </template>
        </el-table>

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
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import type { FormInstance, FormRules } from 'element-plus'
import {
  createInbound,
  listCustomers,
  listInbound,
  listMarks,
  listProducts,
  listWarehouseSlots,
  listWarehouses,
  type Batch,
  type Customer,
  type Mark,
  type Product,
  type Slot,
  type Warehouse
} from '../api/business'
import { errorMessage, measure, newRequestId, todayText } from '../utils/format'

const step = ref(0)
const submitting = ref(false)
const requestId = ref(newRequestId())
const optionsLoading = ref(false)
const slotLoading = ref(false)

const customers = ref<Customer[]>([])
const products = ref<Product[]>([])
const warehouses = ref<Warehouse[]>([])
const slots = ref<Slot[]>([])
const marks = ref<Mark[]>([])

const formRef = ref<FormInstance>()
const form = reactive<{
  customerId: number | undefined
  productId: number | undefined
  warehouseId: number | undefined
  slotId: number | undefined
  containerNo: string
  markNo: string
  markId: number | undefined
  boxes: number
  volumeCbm: number
  weightTon: number | undefined
  inboundAt: string
}>({
  customerId: undefined,
  productId: undefined,
  warehouseId: undefined,
  slotId: undefined,
  containerNo: '',
  markNo: '',
  markId: undefined,
  boxes: 1,
  volumeCbm: 1,
  weightTon: undefined,
  inboundAt: todayText()
})

const positiveNumber = (_rule: unknown, value: unknown, callback: (error?: Error) => void) => {
  const num = Number(value)
  if (!Number.isFinite(num) || num <= 0) {
    callback(new Error('必须大于 0'))
    return
  }
  callback()
}

const rules: FormRules = {
  customerId: [{ required: true, message: '请选择客户', trigger: 'change' }],
  productId: [{ required: true, message: '请选择品名', trigger: 'change' }],
  warehouseId: [{ required: true, message: '请选择仓库', trigger: 'change' }],
  boxes: [{ validator: positiveNumber, trigger: 'blur' }],
  volumeCbm: [{ validator: positiveNumber, trigger: 'blur' }]
}

const rows = ref<Batch[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(10)
const listLoading = ref(false)
const listError = ref('')

const activeCustomers = computed(() => customers.value.filter((item) => item.status === 'active'))
const activeProducts = computed(() => products.value.filter((item) => item.status === 'active'))
const activeWarehouses = computed(() => warehouses.value.filter((item) => item.status === 'active'))

const selectedProduct = computed(() => products.value.find((item) => item.id === form.productId) ?? null)
const customerMarks = computed(() =>
  marks.value.filter(
    (item) => item.customerId === form.customerId && item.status === 'active'
  )
)

const autoWeight = computed<number | null>(() => {
  if (!selectedProduct.value) return null
  const volume = Number(form.volumeCbm)
  if (!Number.isFinite(volume) || volume <= 0) return null
  return Math.round(volume * selectedProduct.value.density * 1000) / 1000
})

const selectedCustomerLabel = computed(() => {
  const item = customers.value.find((entry) => entry.id === form.customerId)
  return item ? `${item.code} · ${item.name}` : '-'
})
const selectedProductLabel = computed(() => {
  const item = products.value.find((entry) => entry.id === form.productId)
  return item ? `${item.code} · ${item.name}` : '-'
})
const selectedWarehouseLabel = computed(() => {
  const item = warehouses.value.find((entry) => entry.id === form.warehouseId)
  return item ? `${item.code} · ${item.name}` : '-'
})
const selectedSlotLabel = computed(() => {
  if (!form.slotId) return '自动推荐'
  const item = slots.value.find((entry) => entry.id === form.slotId)
  return item ? item.code : '自动推荐'
})

const slotOverflow = computed(() => {
  const slot = slots.value.find((entry) => entry.id === form.slotId)
  if (!slot || !form.volumeCbm) return ''
  const weight = form.weightTon ?? autoWeight.value ?? 0
  const reasons: string[] = []
  if (slot.usedCbm + Number(form.volumeCbm) > slot.capacityCbm) reasons.push('体积超出库位容量')
  if (weight > 0 && slot.usedWeightTon + weight > slot.maxWeightTon) reasons.push('重量超出库位承重')
  return reasons.join('，')
})

function billingLabel(unit: string): string {
  return unit === 'ton_day' ? '吨/天' : '立方/天'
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

function statusTag(status: string): 'success' | 'info' | 'danger' | 'warning' {
  switch (status) {
    case 'confirmed':
      return 'success'
    case 'void':
      return 'danger'
    default:
      return 'info'
  }
}

async function loadOptions() {
  optionsLoading.value = true
  try {
    const [customerPage, productPage, warehousePage, markPage] = await Promise.all([
      listCustomers({ page: 1, pageSize: 100 }),
      listProducts({ page: 1, pageSize: 100 }),
      listWarehouses({ page: 1, pageSize: 100 }),
      listMarks({ page: 1, pageSize: 100 })
    ])
    customers.value = customerPage.items
    products.value = productPage.items
    warehouses.value = warehousePage.items
    marks.value = markPage.items
  } catch (e) {
    ElMessage.error(errorMessage(e, '下拉数据加载失败'))
  } finally {
    optionsLoading.value = false
  }
}

async function loadSlots(warehouseId: number | undefined) {
  slots.value = []
  if (!warehouseId) return
  slotLoading.value = true
  try {
    slots.value = await listWarehouseSlots(warehouseId)
  } catch (e) {
    ElMessage.error(errorMessage(e, '库位加载失败'))
  } finally {
    slotLoading.value = false
  }
}

function onWarehouseChange() {
  form.slotId = undefined
  void loadSlots(form.warehouseId)
}

function onMarkChange() {
  const mark = marks.value.find((item) => item.id === form.markId)
  if (!mark) return
  form.markNo = mark.shortCode
  if (!form.containerNo) form.containerNo = mark.containerNo
}

async function loadList() {
  listLoading.value = true
  listError.value = ''
  try {
    const result = await listInbound({ page: page.value, pageSize: pageSize.value })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    listError.value = errorMessage(e, '入库记录加载失败')
    ElMessage.error(listError.value)
  } finally {
    listLoading.value = false
  }
}

function onPageChange(value: number) {
  page.value = value
  void loadList()
}

async function nextStep() {
  if (!formRef.value) return
  const fields =
    step.value === 0
      ? ['customerId', 'productId', 'warehouseId']
      : ['boxes', 'volumeCbm']
  try {
    const valid = await formRef.value.validateField(fields).catch(() => false)
    if (valid === false) return
  } catch {
    return
  }
  step.value += 1
}

function resetForm() {
  form.customerId = undefined
  form.productId = undefined
  form.warehouseId = undefined
  form.slotId = undefined
  form.containerNo = ''
  form.markNo = ''
  form.markId = undefined
  form.boxes = 1
  form.volumeCbm = 1
  form.weightTon = undefined
  form.inboundAt = todayText()
  requestId.value = newRequestId()
  slots.value = []
  step.value = 0
  formRef.value?.clearValidate()
}

async function submit() {
  if (!formRef.value) return
  const valid = await formRef.value.validate().catch(() => false)
  if (!valid) return
  if (!form.customerId || !form.productId || !form.warehouseId) return
  submitting.value = true
  try {
    const batch = await createInbound({
      customerId: form.customerId,
      productId: form.productId,
      warehouseId: form.warehouseId,
      slotId: form.slotId ?? null,
      containerNo: form.containerNo,
      markNo: form.markNo,
      markId: form.markId ?? null,
      boxes: form.boxes,
      volumeCbm: form.volumeCbm,
      weightTon: form.weightTon ?? undefined,
      inboundAt: form.inboundAt || undefined,
      clientRequestId: requestId.value
    })
    ElMessage.success(`入库成功：批次号 ${batch.batchNo}，库位 ${batch.slotCode}`)
    resetForm()
    page.value = 1
    await loadList()
  } catch (e) {
    ElMessage.error(errorMessage(e, '入库失败'))
  } finally {
    submitting.value = false
  }
}

onMounted(() => {
  void loadOptions()
  void loadList()
})
</script>
