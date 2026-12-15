<template>
  <div>
    <div class="page-head">
      <div>
        <h1>品名管理</h1>
        <p class="muted">维护品名编码、规格与密度，密度用于入库时按体积自动折算重量。</p>
      </div>
      <el-button v-if="canWrite" type="primary" @click="openCreate">新建品名</el-button>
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

    <el-card shadow="never" class="panel-card">
      <div class="filters">
        <el-input
          v-model="keyword"
          placeholder="编码 / 品名 / 规格"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
        <el-button type="primary" plain @click="onSearch">搜索</el-button>
        <el-button @click="onReset">重置</el-button>
        <span class="spacer" />
        <span class="muted">共 {{ total }} 个品名</span>
      </div>

      <el-table v-loading="loading" :data="rows" border stripe>
        <el-table-column prop="code" label="编码" width="120" />
        <el-table-column prop="name" label="品名" min-width="160" show-overflow-tooltip />
        <el-table-column prop="spec" label="规格" min-width="140" show-overflow-tooltip />
        <el-table-column label="密度" width="100" align="right">
          <template #default="{ row }">{{ measure(row.density) }}</template>
        </el-table-column>
        <el-table-column label="默认计费" width="110">
          <template #default="{ row }">{{ billingLabel(row.billingUnit) }}</template>
        </el-table-column>
        <el-table-column label="状态" width="90">
          <template #default="{ row }">
            <el-tag :type="row.status === 'active' ? 'success' : 'info'" size="small" effect="plain">
              {{ row.status === 'active' ? '启用' : '停用' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="创建时间" width="170">
          <template #default="{ row }">{{ dateTime(row.createdAt) }}</template>
        </el-table-column>
        <el-table-column v-if="canWrite" label="操作" width="140" fixed="right">
          <template #default="{ row }">
            <el-button link type="primary" @click="openEdit(row)">编辑</el-button>
            <el-button
              link
              :type="row.status === 'active' ? 'danger' : 'success'"
              @click="toggleStatus(row)"
            >
              {{ row.status === 'active' ? '停用' : '启用' }}
            </el-button>
          </template>
        </el-table-column>
        <template #empty>
          <el-empty description="暂无品名数据" />
        </template>
      </el-table>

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
    </el-card>

    <el-dialog
      v-model="dialogVisible"
      :title="editing ? '编辑品名' : '新建品名'"
      width="520px"
      :close-on-click-modal="false"
    >
      <el-form ref="formRef" :model="form" :rules="rules" label-width="100px">
        <el-form-item label="品名编码" prop="code">
          <el-input v-model="form.code" :disabled="!!editing" placeholder="如 P001" maxlength="32" />
        </el-form-item>
        <el-form-item label="品名" prop="name">
          <el-input v-model="form.name" placeholder="请输入品名" maxlength="64" />
        </el-form-item>
        <el-form-item label="规格">
          <el-input v-model="form.spec" placeholder="选填，如 50kg/箱" maxlength="64" />
        </el-form-item>
        <el-form-item label="密度" prop="density">
          <el-input-number v-model="form.density" :min="0.001" :max="100" :precision="3" :step="0.05" />
          <span class="form-tip">吨/立方米，入库时按 体积 × 密度 折算重量</span>
        </el-form-item>
        <el-form-item label="默认计费" prop="billingUnit">
          <el-select v-model="form.billingUnit" style="width: 100%">
            <el-option label="体积 · 立方米/天（cbm_day）" value="cbm_day" />
            <el-option label="重量 · 吨/天（ton_day）" value="ton_day" />
          </el-select>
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
import { ElMessage, ElMessageBox } from 'element-plus'
import type { FormInstance, FormRules } from 'element-plus'
import {
  createProduct,
  listProducts,
  updateProduct,
  type Product,
  type ProductInput
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { dateTime, errorMessage, measure } from '../utils/format'

const canWrite = computed(() => hasPermission('product:write'))

const rows = ref<Product[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const keyword = ref('')
const loading = ref(false)
const error = ref('')

const dialogVisible = ref(false)
const editing = ref<Product | null>(null)
const submitting = ref(false)
const formRef = ref<FormInstance>()
const form = reactive<ProductInput>({
  code: '',
  name: '',
  spec: '',
  density: 0.3,
  billingUnit: 'cbm_day'
})

const rules: FormRules = {
  code: [{ required: true, message: '请输入品名编码', trigger: 'blur' }],
  name: [{ required: true, message: '请输入品名', trigger: 'blur' }],
  density: [{ required: true, message: '请输入密度', trigger: 'blur' }],
  billingUnit: [{ required: true, message: '请选择默认计费方式', trigger: 'change' }]
}

function billingLabel(unit: string): string {
  return unit === 'ton_day' ? '吨/天' : '立方/天'
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listProducts({
      page: page.value,
      pageSize: pageSize.value,
      keyword: keyword.value.trim()
    })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    error.value = errorMessage(e, '品名列表加载失败')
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

function openCreate() {
  editing.value = null
  form.code = ''
  form.name = ''
  form.spec = ''
  form.density = 0.3
  form.billingUnit = 'cbm_day'
  formRef.value?.clearValidate()
  dialogVisible.value = true
}

function openEdit(row: Product) {
  editing.value = row
  form.code = row.code
  form.name = row.name
  form.spec = row.spec
  form.density = row.density
  form.billingUnit = row.billingUnit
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
      await updateProduct(editing.value.id, {
        name: form.name,
        spec: form.spec,
        density: form.density,
        billingUnit: form.billingUnit
      })
      ElMessage.success('品名已更新')
    } else {
      await createProduct({ ...form })
      ElMessage.success('品名已创建')
    }
    dialogVisible.value = false
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '保存失败'))
  } finally {
    submitting.value = false
  }
}

async function toggleStatus(row: Product) {
  const next = row.status === 'active' ? 'disabled' : 'active'
  try {
    await ElMessageBox.confirm(
      next === 'active' ? `确认启用品名「${row.name}」？` : `确认停用品名「${row.name}」？`,
      '状态变更',
      { type: 'warning', confirmButtonText: '确认', cancelButtonText: '取消' }
    )
  } catch {
    return
  }
  try {
    await updateProduct(row.id, { status: next })
    ElMessage.success(next === 'active' ? '已启用' : '已停用')
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '状态变更失败'))
  }
}

onMounted(load)
</script>
