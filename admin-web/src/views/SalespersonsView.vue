<template>
  <div>
    <div class="kpis">
      <div class="kpi">
        <div class="lb">业务员</div>
        <div class="val">{{ total }}<small>人</small></div>
        <div class="sub">当前筛选口径</div>
      </div>
      <div class="kpi">
        <div class="lb">负责唛头</div>
        <div class="val">{{ markTotal }}<small>条</small></div>
        <div class="sub">当前页合计</div>
      </div>
      <div class="kpi">
        <div class="lb">在库批次</div>
        <div class="val">{{ batchTotal }}<small>笔</small></div>
        <div class="sub">当前页合计</div>
      </div>
      <div class="kpi">
        <div class="lb">在库方数</div>
        <div class="val">{{ measure(cbmTotal) }}<small>m³</small></div>
        <div class="sub">当前页合计</div>
      </div>
    </div>

    <div class="toolbar">
      <div class="search">
        <el-input
          v-model="keyword"
          placeholder="工号 / 姓名 / 手机"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
      </div>
      <el-select v-model="status" placeholder="全部状态" clearable style="width: 120px">
        <el-option label="启用" value="active" />
        <el-option label="停用" value="disabled" />
      </el-select>
      <el-button type="primary" plain @click="onSearch">查询</el-button>
      <el-button @click="onReset">重置</el-button>
      <span class="grow" />
      <span class="note">共 {{ total }} 人</span>
      <el-button v-if="canWrite" type="primary" @click="openCreate">新建业务员</el-button>
    </div>

    <el-alert v-if="error" :title="error" type="error" :closable="false" show-icon class="page-alert">
      <el-button size="small" plain class="retry-button" @click="load">重试</el-button>
    </el-alert>

    <div class="card">
      <div class="card-h">
        <h2>业务员档案</h2>
        <span class="hint">工号由系统自动生成；停用只影响新建唛头下拉</span>
      </div>
      <div class="card-b flush">
        <el-table v-loading="loading" :data="rows" size="small">
          <el-table-column label="工号" width="100">
            <template #default="{ row }"><span class="mono">{{ row.code }}</span></template>
          </el-table-column>
          <el-table-column prop="name" label="姓名" min-width="110">
            <template #default="{ row }"><b>{{ row.name }}</b></template>
          </el-table-column>
          <el-table-column prop="phone" label="手机" width="130" class-name="mono" />
          <el-table-column label="负责唛头" width="96" align="right">
            <template #default="{ row }">{{ row.markCount }}</template>
          </el-table-column>
          <el-table-column label="在库批次" width="96" align="right">
            <template #default="{ row }">{{ row.stockBatches }}</template>
          </el-table-column>
          <el-table-column label="在库方数" width="100" align="right">
            <template #default="{ row }">{{ measure(row.stockCbm) }}</template>
          </el-table-column>
          <el-table-column prop="note" label="备注" min-width="150" show-overflow-tooltip />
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
            <div class="empty"><b>暂无业务员</b>新建后即可分配给唛头</div>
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
      :title="editing ? '编辑业务员' : '新建业务员'"
      width="500px"
      :close-on-click-modal="false"
    >
      <el-form ref="formRef" :model="form" :rules="rules" label-width="80px">
        <el-form-item label="姓名" prop="name">
          <el-input v-model="form.name" placeholder="请输入业务员姓名" maxlength="32" />
        </el-form-item>
        <el-form-item label="手机">
          <el-input v-model="form.phone" placeholder="选填" maxlength="32" />
        </el-form-item>
        <el-form-item label="备注">
          <el-input v-model="form.note" type="textarea" :rows="2" placeholder="选填" maxlength="128" />
        </el-form-item>
        <el-form-item v-if="editing" label="状态">
          <el-radio-group v-model="form.status">
            <el-radio value="active">启用</el-radio>
            <el-radio value="disabled">停用</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item v-if="editing" label="工号">
          <span class="mono">{{ editing.code }}</span>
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
  createSalesperson,
  listSalespersons,
  updateSalesperson,
  type Salesperson,
  type SalespersonInput
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage, measure, newRequestId } from '../utils/format'

const canWrite = computed(() => hasPermission('salesperson:write'))

const rows = ref<Salesperson[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const loading = ref(false)
const error = ref('')
const keyword = ref('')
const status = ref('')

const markTotal = computed(() => rows.value.reduce((sum, row) => sum + row.markCount, 0))
const batchTotal = computed(() => rows.value.reduce((sum, row) => sum + row.stockBatches, 0))
const cbmTotal = computed(() => rows.value.reduce((sum, row) => sum + row.stockCbm, 0))

const dialogVisible = ref(false)
const editing = ref<Salesperson | null>(null)
const submitting = ref(false)
const requestId = ref(newRequestId())
const formRef = ref<FormInstance>()
const form = reactive<SalespersonInput>({ name: '', phone: '', note: '', status: 'active' })

const rules: FormRules = {
  name: [{ required: true, message: '请输入业务员姓名', trigger: 'blur' }]
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listSalespersons({
      page: page.value,
      pageSize: pageSize.value,
      keyword: keyword.value.trim(),
      status: status.value || undefined
    })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    error.value = errorMessage(e, '业务员加载失败')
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
  status.value = ''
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
  form.name = ''
  form.phone = ''
  form.note = ''
  form.status = 'active'
  requestId.value = newRequestId()
  formRef.value?.clearValidate()
  dialogVisible.value = true
}

function openEdit(row: Salesperson) {
  editing.value = row
  form.name = row.name
  form.phone = row.phone
  form.note = row.note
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
      await updateSalesperson(editing.value.id, {
        name: form.name,
        phone: form.phone,
        note: form.note,
        status: form.status
      })
      ElMessage.success('业务员已更新')
    } else {
      const created = await createSalesperson({ ...form, clientRequestId: requestId.value })
      ElMessage.success(`业务员 ${created.name} 已创建（工号 ${created.code}）`)
    }
    dialogVisible.value = false
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '保存失败'))
  } finally {
    submitting.value = false
  }
}

onMounted(load)
</script>
