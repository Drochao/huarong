<template>
  <div>
    <div class="toolbar">
      <span class="note">维护客户档案与仓租费率，入库时按客户默认费率计费。</span>
      <div class="search">
        <el-input
          v-model="keyword"
          placeholder="编码 / 名称 / 联系人 / 电话"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
      </div>
      <el-button type="primary" plain @click="onSearch">搜索</el-button>
      <el-button @click="onReset">重置</el-button>
      <span class="grow" />
      <span class="note">共 {{ total }} 个客户</span>
      <el-button v-if="canWrite" type="primary" @click="openCreate">新建客户</el-button>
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
      <div class="card-b flush">
        <el-table v-loading="loading" :data="rows">
          <el-table-column prop="code" label="编码" width="120" class-name="mono" />
          <el-table-column prop="name" label="客户名称" min-width="180" show-overflow-tooltip>
            <template #default="{ row }"><b>{{ row.name }}</b></template>
          </el-table-column>
          <el-table-column prop="alias" label="别名" width="130" show-overflow-tooltip>
            <template #default="{ row }">
              <span :class="row.alias ? '' : 'muted'">{{ row.alias || '—' }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="contact" label="联系人" width="110">
            <template #default="{ row }">
              <span :class="row.contact ? '' : 'muted'">{{ row.contact || '—' }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="phone" label="电话" width="140">
            <template #default="{ row }">
              <span :class="row.phone ? 'mono' : 'muted'">{{ row.phone || '—' }}</span>
            </template>
          </el-table-column>
          <el-table-column label="状态" width="90">
            <template #default="{ row }">
              <span class="pill" :class="row.status === 'active' ? 'ok' : 'mute'">
                {{ row.status === 'active' ? '启用' : '停用' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="创建时间" width="170">
            <template #default="{ row }"><span class="muted">{{ dateTime(row.createdAt) }}</span></template>
          </el-table-column>
          <el-table-column label="操作" width="220" fixed="right">
            <template #default="{ row }">
              <el-button link type="primary" @click="openRates(row)">费率</el-button>
              <el-button v-if="canWrite" link type="primary" @click="openEdit(row)">编辑</el-button>
              <el-button
                v-if="canWrite"
                link
                :type="row.status === 'active' ? 'danger' : 'success'"
                @click="toggleStatus(row)"
              >
                {{ row.status === 'active' ? '停用' : '启用' }}
              </el-button>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无客户数据</b>调整关键词后再看</div>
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
      :title="editing ? '编辑客户' : '新建客户'"
      width="520px"
      :close-on-click-modal="false"
    >
      <el-form ref="formRef" :model="form" :rules="rules" label-width="90px">
        <el-form-item label="客户编码" prop="code">
          <el-input v-model="form.code" :disabled="!!editing" placeholder="如 C001" maxlength="32" />
        </el-form-item>
        <el-form-item label="客户名称" prop="name">
          <el-input v-model="form.name" placeholder="请输入客户名称" maxlength="64" />
        </el-form-item>
        <el-form-item label="别名">
          <el-input v-model="form.alias" placeholder="选填" maxlength="64" />
        </el-form-item>
        <el-form-item label="联系人">
          <el-input v-model="form.contact" placeholder="选填" maxlength="32" />
        </el-form-item>
        <el-form-item label="电话">
          <el-input v-model="form.phone" placeholder="选填" maxlength="32" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="dialogVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submit">保存</el-button>
        </div>
      </template>
    </el-dialog>

    <el-drawer v-model="rateDrawer" :title="`费率 · ${rateCustomer?.name ?? ''}`" size="620px">
      <div class="toolbar">
        <el-button v-if="canWrite" type="primary" size="small" @click="openRateCreate">新增费率</el-button>
        <span class="grow" />
        <span class="note">共 {{ rates.length }} 条费率</span>
      </div>

      <div class="card">
        <div class="card-b flush">
          <el-table v-loading="rateLoading" :data="rates" size="small">
            <el-table-column prop="name" label="费率名称" min-width="120" show-overflow-tooltip>
              <template #default="{ row }"><b>{{ row.name }}</b></template>
            </el-table-column>
            <el-table-column label="单价" width="100" align="right">
              <template #default="{ row }">{{ money(row.unitPrice) }}</template>
            </el-table-column>
            <el-table-column prop="freeDays" label="免租天数" width="90" align="right" />
            <el-table-column label="计费单位" width="110">
              <template #default="{ row }">{{ billingLabel(row.billingUnit) }}</template>
            </el-table-column>
            <el-table-column label="默认" width="80">
              <template #default="{ row }">
                <span v-if="row.isDefault === 1" class="pill ok">默认</span>
                <span v-else class="muted">—</span>
              </template>
            </el-table-column>
            <el-table-column label="状态" width="80">
              <template #default="{ row }">
                <span class="pill" :class="row.status === 'active' ? 'ok' : 'mute'">
                  {{ row.status === 'active' ? '启用' : '停用' }}
                </span>
              </template>
            </el-table-column>
            <el-table-column v-if="canWrite" label="操作" width="70" fixed="right">
              <template #default="{ row }">
                <el-button link type="primary" @click="openRateEdit(row)">编辑</el-button>
              </template>
            </el-table-column>
            <template #empty>
              <div class="empty"><b>暂无费率</b>可为该客户新增计费方案</div>
            </template>
          </el-table>
        </div>
      </div>

      <p class="form-tip">计费单位 cbm_day 按体积立方米计费，ton_day 按重量吨计费。</p>
    </el-drawer>

    <el-dialog
      v-model="rateDialogVisible"
      :title="rateEditing ? '编辑费率' : '新增费率'"
      width="520px"
      :close-on-click-modal="false"
      append-to-body
    >
      <el-form ref="rateFormRef" :model="rateForm" :rules="rateRules" label-width="100px">
        <el-form-item label="费率名称" prop="name">
          <el-input v-model="rateForm.name" placeholder="如 标准仓租" maxlength="64" />
        </el-form-item>
        <el-form-item label="单价" prop="unitPrice">
          <el-input-number v-model="rateForm.unitPrice" :min="0" :precision="2" :step="0.1" />
        </el-form-item>
        <el-form-item label="免租天数" prop="freeDays">
          <el-input-number v-model="rateForm.freeDays" :min="0" :max="3650" :step="1" />
        </el-form-item>
        <el-form-item label="计费单位" prop="billingUnit">
          <el-select v-model="rateForm.billingUnit" style="width: 100%">
            <el-option label="体积 · 立方米/天（cbm_day）" value="cbm_day" />
            <el-option label="重量 · 吨/天（ton_day）" value="ton_day" />
          </el-select>
        </el-form-item>
        <el-form-item label="设为默认">
          <el-switch v-model="rateForm.isDefault" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="rateDialogVisible = false">取消</el-button>
          <el-button type="primary" :loading="rateSubmitting" @click="submitRate">保存</el-button>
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
  createCustomer,
  createCustomerRate,
  listCustomerRates,
  listCustomers,
  updateCustomer,
  updateCustomerRate,
  type Customer,
  type CustomerInput,
  type CustomerRate,
  type RateInput
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { dateTime, errorMessage, money } from '../utils/format'

const canWrite = computed(() => hasPermission('customer:write'))

const rows = ref<Customer[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const keyword = ref('')
const loading = ref(false)
const error = ref('')

const dialogVisible = ref(false)
const editing = ref<Customer | null>(null)
const submitting = ref(false)
const formRef = ref<FormInstance>()
const form = reactive<CustomerInput>({ code: '', name: '', alias: '', contact: '', phone: '' })

const rules: FormRules = {
  code: [{ required: true, message: '请输入客户编码', trigger: 'blur' }],
  name: [{ required: true, message: '请输入客户名称', trigger: 'blur' }]
}

const rateDrawer = ref(false)
const rateCustomer = ref<Customer | null>(null)
const rates = ref<CustomerRate[]>([])
const rateLoading = ref(false)
const rateDialogVisible = ref(false)
const rateEditing = ref<CustomerRate | null>(null)
const rateSubmitting = ref(false)
const rateFormRef = ref<FormInstance>()
const rateForm = reactive<RateInput>({
  name: '',
  unitPrice: 0,
  freeDays: 0,
  billingUnit: 'cbm_day',
  isDefault: false
})

const rateRules: FormRules = {
  name: [{ required: true, message: '请输入费率名称', trigger: 'blur' }],
  unitPrice: [{ required: true, message: '请输入单价', trigger: 'blur' }],
  billingUnit: [{ required: true, message: '请选择计费单位', trigger: 'change' }]
}

function billingLabel(unit: string): string {
  return unit === 'ton_day' ? '吨/天' : '立方/天'
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listCustomers({
      page: page.value,
      pageSize: pageSize.value,
      keyword: keyword.value.trim()
    })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    error.value = errorMessage(e, '客户列表加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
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

function onSizeChange(value: number) {
  pageSize.value = value
  page.value = 1
  void load()
}

function resetForm() {
  form.code = ''
  form.name = ''
  form.alias = ''
  form.contact = ''
  form.phone = ''
  formRef.value?.clearValidate()
}

function openCreate() {
  editing.value = null
  resetForm()
  dialogVisible.value = true
}

function openEdit(row: Customer) {
  editing.value = row
  form.code = row.code
  form.name = row.name
  form.alias = row.alias
  form.contact = row.contact
  form.phone = row.phone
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
      await updateCustomer(editing.value.id, {
        name: form.name,
        alias: form.alias,
        contact: form.contact,
        phone: form.phone
      })
      ElMessage.success('客户已更新')
    } else {
      await createCustomer({ ...form })
      ElMessage.success('客户已创建')
    }
    dialogVisible.value = false
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '保存失败'))
  } finally {
    submitting.value = false
  }
}

async function toggleStatus(row: Customer) {
  const next = row.status === 'active' ? 'disabled' : 'active'
  try {
    await ElMessageBox.confirm(
      next === 'active' ? `确认启用客户「${row.name}」？` : `确认停用客户「${row.name}」？停用后不可入库。`,
      '状态变更',
      { type: 'warning', confirmButtonText: '确认', cancelButtonText: '取消' }
    )
  } catch {
    return
  }
  try {
    await updateCustomer(row.id, { status: next })
    ElMessage.success(next === 'active' ? '已启用' : '已停用')
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '状态变更失败'))
  }
}

async function openRates(row: Customer) {
  rateCustomer.value = row
  rateDrawer.value = true
  rates.value = []
  await loadRates()
}

async function loadRates() {
  if (!rateCustomer.value) return
  rateLoading.value = true
  try {
    rates.value = await listCustomerRates(rateCustomer.value.id)
  } catch (e) {
    rates.value = []
    ElMessage.error(errorMessage(e, '费率加载失败'))
  } finally {
    rateLoading.value = false
  }
}

function openRateCreate() {
  rateEditing.value = null
  rateForm.name = ''
  rateForm.unitPrice = 0
  rateForm.freeDays = 0
  rateForm.billingUnit = 'cbm_day'
  rateForm.isDefault = false
  rateFormRef.value?.clearValidate()
  rateDialogVisible.value = true
}

function openRateEdit(row: CustomerRate) {
  rateEditing.value = row
  rateForm.name = row.name
  rateForm.unitPrice = row.unitPrice
  rateForm.freeDays = row.freeDays
  rateForm.billingUnit = row.billingUnit
  rateForm.isDefault = row.isDefault === 1
  rateFormRef.value?.clearValidate()
  rateDialogVisible.value = true
}

async function submitRate() {
  if (!rateFormRef.value || !rateCustomer.value) return
  const valid = await rateFormRef.value.validate().catch(() => false)
  if (!valid) return
  rateSubmitting.value = true
  try {
    if (rateEditing.value) {
      await updateCustomerRate(rateCustomer.value.id, rateEditing.value.id, { ...rateForm })
      ElMessage.success('费率已更新')
    } else {
      await createCustomerRate(rateCustomer.value.id, { ...rateForm })
      ElMessage.success('费率已创建')
    }
    rateDialogVisible.value = false
    await loadRates()
  } catch (e) {
    ElMessage.error(errorMessage(e, '费率保存失败'))
  } finally {
    rateSubmitting.value = false
  }
}

onMounted(load)
</script>
