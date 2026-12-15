<template>
  <div>
    <div class="kpis">
      <div class="kpi">
        <div class="lb">唛头档案</div>
        <div class="val">{{ total }}<small>条</small></div>
        <div class="sub">当前筛选口径</div>
      </div>
      <div class="kpi">
        <div class="lb">在库箱数</div>
        <div class="val">{{ stockBoxes }}<small>箱</small></div>
        <div class="sub">关联批次剩余箱数</div>
      </div>
      <div class="kpi">
        <div class="lb">在库方数</div>
        <div class="val">{{ measure(stockCbm) }}<small>m³</small></div>
        <div class="sub">关联批次剩余体积</div>
      </div>
      <div class="kpi">
        <div class="lb">预估仓租</div>
        <div class="val">{{ money(stockRent) }}<small>元</small></div>
        <div class="sub">按批次快照费率估算</div>
      </div>
    </div>

    <div class="toolbar">
      <el-select v-model="filters.customerId" placeholder="全部客户" clearable filterable style="width: 170px">
        <el-option v-for="item in customers" :key="item.id" :label="item.name" :value="item.id" />
      </el-select>
      <el-select v-model="filters.salespersonId" placeholder="全部业务员" clearable filterable style="width: 150px">
        <el-option v-for="item in salespersons" :key="item.id" :label="item.name" :value="item.id" />
      </el-select>
      <el-select v-model="filters.status" placeholder="全部状态" clearable style="width: 120px">
        <el-option label="启用" value="active" />
        <el-option label="停用" value="disabled" />
      </el-select>
      <div class="search">
        <el-input
          v-model="filters.keyword"
          placeholder="短码 / 唛头原文 / 柜号 / 订单"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
      </div>
      <el-button type="primary" plain @click="onSearch">查询</el-button>
      <el-button @click="onReset">重置</el-button>
      <span class="grow" />
      <span class="note">共 {{ total }} 条</span>
      <el-button v-if="canWrite" type="primary" @click="openCreate">新建唛头</el-button>
    </div>

    <el-alert v-if="error" :title="error" type="error" :closable="false" show-icon class="page-alert">
      <el-button size="small" plain class="retry-button" @click="load">重试</el-button>
    </el-alert>

    <div class="card">
      <div class="card-h">
        <h2>唛头档案</h2>
        <span class="hint">内部短码仅作索引；唛头原文照录，修改不回写历史批次</span>
      </div>
      <div class="card-b flush">
        <el-table v-loading="loading" :data="rows" size="small">
          <el-table-column label="内部短码" width="110">
            <template #default="{ row }"><b class="mono">{{ row.shortCode }}</b></template>
          </el-table-column>
          <el-table-column prop="customerName" label="客户" min-width="120" show-overflow-tooltip />
          <el-table-column label="业务员" width="100">
            <template #default="{ row }">{{ row.salespersonName || '—' }}</template>
          </el-table-column>
          <el-table-column prop="markText" label="客户唛头原文" min-width="180" show-overflow-tooltip />
          <el-table-column prop="usageNote" label="用途 / 订单" min-width="120" show-overflow-tooltip />
          <el-table-column prop="containerNo" label="柜号" min-width="110" class-name="mono" show-overflow-tooltip />
          <el-table-column label="关联批次" width="86" align="right">
            <template #default="{ row }">{{ row.batchCount }}</template>
          </el-table-column>
          <el-table-column label="在库箱数" width="86" align="right">
            <template #default="{ row }">{{ row.stockBoxes }}</template>
          </el-table-column>
          <el-table-column label="在库方数" width="86" align="right">
            <template #default="{ row }">{{ measure(row.stockCbm) }}</template>
          </el-table-column>
          <el-table-column label="预估仓租" width="100" align="right">
            <template #default="{ row }">{{ money(row.estimatedRent) }}</template>
          </el-table-column>
          <el-table-column label="状态" width="80">
            <template #default="{ row }">
              <span class="pill" :class="row.status === 'active' ? 'ok' : 'mute'">
                {{ row.status === 'active' ? '启用' : '停用' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column v-if="canWrite" label="操作" width="90" fixed="right">
            <template #default="{ row }">
              <el-button link type="primary" @click="openEdit(row)">编辑</el-button>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无唛头</b>调整筛选或新建一条唛头档案</div>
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

    <el-dialog
      v-model="dialogVisible"
      :title="editing ? '编辑唛头' : '新建唛头'"
      width="560px"
      :close-on-click-modal="false"
    >
      <el-form ref="formRef" :model="form" :rules="rules" label-width="100px">
        <el-form-item label="客户" prop="customerId">
          <el-select v-model="form.customerId" placeholder="请选择客户" filterable style="width: 100%">
            <el-option
              v-for="item in customers"
              :key="item.id"
              :label="`${item.code} · ${item.name}`"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="内部短码" prop="shortCode">
          <el-input v-model="form.shortCode" placeholder="如 AG-04" maxlength="32" />
        </el-form-item>
        <el-form-item label="唛头原文" prop="markText">
          <el-input
            v-model="form.markText"
            type="textarea"
            :rows="3"
            placeholder="按客户印刷件照录，支持多行"
            maxlength="500"
            show-word-limit
          />
        </el-form-item>
        <el-form-item label="业务员">
          <el-select v-model="form.salespersonId" placeholder="选填，仅启用业务员" clearable style="width: 100%">
            <el-option v-for="item in activeSalespersons" :key="item.id" :label="`${item.code} · ${item.name}`" :value="item.id" />
          </el-select>
        </el-form-item>
        <el-form-item label="柜号">
          <el-input v-model="form.containerNo" placeholder="选填，入库时带出" maxlength="64" />
        </el-form-item>
        <el-form-item label="用途 / 订单">
          <el-input v-model="form.usageNote" placeholder="选填" maxlength="64" />
        </el-form-item>
        <el-form-item v-if="editing" label="状态">
          <el-radio-group v-model="form.status">
            <el-radio value="active">启用</el-radio>
            <el-radio value="disabled">停用</el-radio>
          </el-radio-group>
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="dialogVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submit">保存</el-button>
        </div>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import type { FormInstance, FormRules } from 'element-plus'
import {
  createMark,
  listCustomers,
  listMarks,
  listSalespersons,
  updateMark,
  type Customer,
  type Mark,
  type MarkInput,
  type Salesperson
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage, measure, money, newRequestId } from '../utils/format'

const canWrite = computed(() => hasPermission('mark:write'))

const rows = ref<Mark[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const loading = ref(false)
const error = ref('')

const customers = ref<Customer[]>([])
const salespersons = ref<Salesperson[]>([])
const activeSalespersons = computed(() => salespersons.value.filter((item) => item.status === 'active'))
const stockBoxes = computed(() => rows.value.reduce((sum, row) => sum + row.stockBoxes, 0))
const stockCbm = computed(() => rows.value.reduce((sum, row) => sum + row.stockCbm, 0))
const stockRent = computed(() => rows.value.reduce((sum, row) => sum + row.estimatedRent, 0))

const filters = reactive<{
  customerId: number | undefined
  salespersonId: number | undefined
  status: string
  keyword: string
}>({
  customerId: undefined,
  salespersonId: undefined,
  status: '',
  keyword: ''
})

const dialogVisible = ref(false)
const editing = ref<Mark | null>(null)
const submitting = ref(false)
const requestId = ref(newRequestId())
const formRef = ref<FormInstance>()
const form = reactive<MarkInput>({
  shortCode: '',
  customerId: 0,
  salespersonId: null,
  markText: '',
  usageNote: '',
  containerNo: '',
  status: 'active'
})

const rules: FormRules = {
  customerId: [{ required: true, message: '请选择客户', trigger: 'change' }],
  shortCode: [{ required: true, message: '请输入内部短码', trigger: 'blur' }],
  markText: [{ required: true, message: '请输入唛头原文', trigger: 'blur' }]
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listMarks({
      page: page.value,
      pageSize: pageSize.value,
      customerId: filters.customerId,
      salespersonId: filters.salespersonId,
      status: filters.status || undefined,
      keyword: filters.keyword.trim()
    })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    error.value = errorMessage(e, '唛头加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
  }
}

async function loadOptions() {
  try {
    const [customerPage, salespersonPage] = await Promise.all([
      listCustomers({ page: 1, pageSize: 100 }),
      listSalespersons({ page: 1, pageSize: 100 })
    ])
    customers.value = customerPage.items
    salespersons.value = salespersonPage.items
  } catch (e) {
    ElMessage.error(errorMessage(e, '下拉数据加载失败'))
  }
}

function onSearch() {
  page.value = 1
  void load()
}

function onReset() {
  filters.customerId = undefined
  filters.salespersonId = undefined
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

function openCreate() {
  editing.value = null
  form.shortCode = ''
  form.customerId = customers.value[0]?.id ?? 0
  form.salespersonId = null
  form.markText = ''
  form.usageNote = ''
  form.containerNo = ''
  form.status = 'active'
  requestId.value = newRequestId()
  formRef.value?.clearValidate()
  dialogVisible.value = true
}

function openEdit(row: Mark) {
  editing.value = row
  form.shortCode = row.shortCode
  form.customerId = row.customerId
  form.salespersonId = row.salespersonId
  form.markText = row.markText
  form.usageNote = row.usageNote
  form.containerNo = row.containerNo
  form.status = row.status
  formRef.value?.clearValidate()
  dialogVisible.value = true
}

async function submit() {
  if (!formRef.value) return
  const valid = await formRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    if (editing.value) {
      await updateMark(editing.value.id, {
        shortCode: form.shortCode,
        customerId: form.customerId,
        salespersonId: form.salespersonId ?? 0,
        markText: form.markText,
        usageNote: form.usageNote,
        containerNo: form.containerNo,
        status: form.status
      })
      ElMessage.success('唛头已更新')
    } else {
      const created = await createMark({ ...form, clientRequestId: requestId.value })
      ElMessage.success(`唛头 ${created.shortCode} 已创建`)
    }
    dialogVisible.value = false
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '保存失败'))
  } finally {
    submitting.value = false
  }
}

onMounted(() => {
  void loadOptions()
  void load()
})
</script>
