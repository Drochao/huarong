<template>
  <div>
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

    <div class="toolbar">
      <span class="note">设备绑定哪个仓，就只能录哪个仓的单；换仓必须解绑后重绑。</span>
      <div class="search">
        <el-input
          v-model="keyword"
          placeholder="设备编号 / 仓库名称"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
      </div>
      <el-button type="primary" @click="onSearch">搜索</el-button>
      <el-button @click="onReset">重置</el-button>
      <span class="grow" />
      <span class="note">共 {{ total }} 台设备</span>
      <el-button v-if="canWrite" type="primary" @click="openCreate">新建设备</el-button>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>一体机设备</h2>
        <span class="hint">解绑后设备上的历史单据仍保留在原仓库</span>
      </div>
      <div class="card-b flush">
        <el-table v-loading="loading" :data="rows">
          <el-table-column prop="deviceNo" label="设备编号" min-width="160" class-name="mono" show-overflow-tooltip />
          <el-table-column label="绑定仓库" min-width="180">
            <template #default="{ row }">
              <template v-if="row.warehouseName">
                <span class="wh-tag">{{ warehouseOptions.find((w) => w.id === row.warehouseId)?.code ?? '—' }}</span>
                {{ row.warehouseName }}
              </template>
              <span v-else class="muted">未绑定</span>
            </template>
          </el-table-column>
          <el-table-column label="绑定时间" width="170">
            <template #default="{ row }">{{ dateTime(row.boundAt) }}</template>
          </el-table-column>
          <el-table-column label="创建时间" width="170">
            <template #default="{ row }">{{ dateTime(row.createdAt) }}</template>
          </el-table-column>
          <el-table-column label="状态" width="100">
            <template #default="{ row }">
              <span class="pill" :class="row.status === 'bound' ? 'ok' : 'wait'">
                {{ row.status === 'bound' ? '已绑定' : '未绑定' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column v-if="canWrite" label="操作" width="160" fixed="right">
            <template #default="{ row }">
              <el-button link type="primary" @click="openBind(row)">
                {{ row.status === 'bound' ? '改绑' : '绑定' }}
              </el-button>
              <el-button v-if="row.status === 'bound'" link type="danger" @click="unbind(row)">解绑</el-button>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无数据</b>换个筛选条件试试</div>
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
      </div>
    </div>

    <el-dialog v-model="createVisible" title="新建设备" width="460px" :close-on-click-modal="false">
      <el-form ref="createFormRef" :model="createForm" :rules="createRules" label-width="100px">
        <el-form-item label="设备编号" prop="deviceNo">
          <el-input v-model="createForm.deviceNo" placeholder="请输入设备编号" maxlength="64" />
        </el-form-item>
        <el-form-item label="绑定仓库">
          <el-select v-model="createForm.warehouseId" placeholder="可留空，稍后绑定" clearable style="width: 100%">
            <el-option
              v-for="item in warehouseOptions"
              :key="item.id"
              :label="`${item.code} · ${item.name}`"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="createVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitCreate">保存</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog
      v-model="bindVisible"
      :title="`绑定仓库 · ${bindingDevice?.deviceNo ?? ''}`"
      width="460px"
      :close-on-click-modal="false"
    >
      <el-form label-width="100px">
        <el-form-item label="绑定仓库">
          <el-select v-model="bindWarehouseId" placeholder="请选择仓库" style="width: 100%">
            <el-option
              v-for="item in warehouseOptions"
              :key="item.id"
              :label="`${item.code} · ${item.name}`"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="bindVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitBind">保存</el-button>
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
  createDevice,
  listDevices,
  listWarehouses,
  updateDevice,
  type Device,
  type Warehouse
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { dateTime, errorMessage } from '../utils/format'

const canWrite = computed(() => hasPermission('device:write'))

const rows = ref<Device[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const keyword = ref('')
const loading = ref(false)
const error = ref('')

const warehouseOptions = ref<Warehouse[]>([])

const createVisible = ref(false)
const submitting = ref(false)
const createFormRef = ref<FormInstance>()
const createForm = reactive<{ deviceNo: string; warehouseId: number | undefined }>({
  deviceNo: '',
  warehouseId: undefined
})
const createRules: FormRules = {
  deviceNo: [{ required: true, message: '请输入设备编号', trigger: 'blur' }]
}

const bindVisible = ref(false)
const bindingDevice = ref<Device | null>(null)
const bindWarehouseId = ref<number | undefined>(undefined)

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listDevices({
      page: page.value,
      pageSize: pageSize.value,
      keyword: keyword.value.trim()
    })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    error.value = errorMessage(e, '设备列表加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
  }
}

async function loadWarehouseOptions() {
  try {
    const result = await listWarehouses({ page: 1, pageSize: 100 })
    warehouseOptions.value = result.items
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

function onSizeChange(value: number) {
  pageSize.value = value
  page.value = 1
  void load()
}

function openCreate() {
  createForm.deviceNo = ''
  createForm.warehouseId = undefined
  createFormRef.value?.clearValidate()
  createVisible.value = true
}

async function submitCreate() {
  if (!createFormRef.value) return
  const valid = await createFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    await createDevice({
      deviceNo: createForm.deviceNo.trim(),
      warehouseId: createForm.warehouseId ?? null
    })
    ElMessage.success('设备已创建')
    createVisible.value = false
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '设备创建失败'))
  } finally {
    submitting.value = false
  }
}

function openBind(row: Device) {
  bindingDevice.value = row
  bindWarehouseId.value = row.warehouseId ?? undefined
  bindVisible.value = true
}

async function submitBind() {
  if (!bindingDevice.value) return
  if (!bindWarehouseId.value) {
    ElMessage.warning('请选择要绑定的仓库')
    return
  }
  submitting.value = true
  try {
    await updateDevice(bindingDevice.value.id, {
      warehouseId: bindWarehouseId.value,
      status: 'bound'
    })
    ElMessage.success('绑定成功')
    bindVisible.value = false
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '绑定失败'))
  } finally {
    submitting.value = false
  }
}

async function unbind(row: Device) {
  try {
    await ElMessageBox.confirm(`确认解绑设备「${row.deviceNo}」？`, '解绑确认', {
      type: 'warning',
      confirmButtonText: '解绑',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }
  try {
    await updateDevice(row.id, { status: 'unbound' })
    ElMessage.success('已解绑')
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '解绑失败'))
  }
}

onMounted(() => {
  void loadWarehouseOptions()
  void load()
})
</script>
