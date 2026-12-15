<template>
  <div>
    <div class="page-head">
      <div>
        <h1>仓库与库位</h1>
        <p class="muted">选择左侧仓库查看其库位占用情况，入库时库位可留空由系统自动推荐。</p>
      </div>
      <el-button v-if="canWrite" type="primary" @click="openWarehouseCreate">新建仓库</el-button>
    </div>

    <el-alert
      v-if="warehouseError"
      :title="warehouseError"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" plain class="retry-button" @click="loadWarehouses">重试</el-button>
    </el-alert>

    <el-card shadow="never" class="panel-card">
      <template #header>
        <div class="section-title">
          <span>仓库列表</span>
          <span class="muted">共 {{ warehouseTotal }} 个仓库</span>
        </div>
      </template>

      <div class="filters">
        <el-input
          v-model="warehouseKeyword"
          placeholder="编码 / 名称 / 地址"
          clearable
          @keyup.enter="onWarehouseSearch"
          @clear="onWarehouseSearch"
        />
        <el-button type="primary" plain @click="onWarehouseSearch">搜索</el-button>
      </div>

      <el-table
        v-loading="warehouseLoading"
        :data="warehouses"
        border
        highlight-current-row
        :current-row-key="selectedWarehouse?.id"
        row-key="id"
        @current-change="onWarehouseSelect"
      >
        <el-table-column prop="code" label="编码" width="110" />
        <el-table-column prop="name" label="仓库名称" min-width="160" />
        <el-table-column prop="address" label="地址" min-width="200" show-overflow-tooltip />
        <el-table-column prop="slotCount" label="库位数" width="90" align="right" />
        <el-table-column label="状态" width="90">
          <template #default="{ row }">
            <el-tag :type="row.status === 'active' ? 'success' : 'info'" size="small" effect="plain">
              {{ row.status === 'active' ? '启用' : '停用' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column v-if="canWrite" label="操作" width="90" fixed="right">
          <template #default="{ row }">
            <el-button link type="primary" @click.stop="openWarehouseEdit(row)">编辑</el-button>
          </template>
        </el-table-column>
        <template #empty>
          <el-empty description="暂无仓库数据" />
        </template>
      </el-table>

      <div class="pager">
        <el-pagination
          layout="total, prev, pager, next"
          :total="warehouseTotal"
          :current-page="warehousePage"
          :page-size="warehousePageSize"
          @current-change="onWarehousePageChange"
        />
      </div>
    </el-card>

    <el-card shadow="never" class="panel-card">
      <template #header>
        <div class="section-title">
          <span>
            库位列表
            <span v-if="selectedWarehouse" class="muted">
              · {{ selectedWarehouse.name }}（{{ selectedWarehouse.code }}）
            </span>
          </span>
          <el-button
            v-if="canWrite && selectedWarehouse"
            size="small"
            type="primary"
            @click="openSlotCreate"
          >
            新建库位
          </el-button>
        </div>
      </template>

      <el-alert
        v-if="slotError"
        :title="slotError"
        type="error"
        :closable="false"
        show-icon
        class="page-alert"
      >
        <el-button size="small" plain class="retry-button" @click="loadSlots">重试</el-button>
      </el-alert>

      <el-empty v-if="!selectedWarehouse" description="请选择上方仓库查看库位" />
      <el-table v-else v-loading="slotLoading" :data="slots" border stripe>
        <el-table-column prop="code" label="库位编码" width="120" />
        <el-table-column label="容量（m³）" width="120" align="right">
          <template #default="{ row }">{{ measure(row.capacityCbm) }}</template>
        </el-table-column>
        <el-table-column label="承重（吨）" width="120" align="right">
          <template #default="{ row }">{{ measure(row.maxWeightTon) }}</template>
        </el-table-column>
        <el-table-column label="已用体积" width="120" align="right">
          <template #default="{ row }">{{ measure(row.usedCbm) }}</template>
        </el-table-column>
        <el-table-column label="已用重量" width="120" align="right">
          <template #default="{ row }">{{ measure(row.usedWeightTon) }}</template>
        </el-table-column>
        <el-table-column label="使用率" min-width="180">
          <template #default="{ row }">
            <el-progress
              :percentage="usagePercent(row.usedCbm, row.capacityCbm)"
              :status="usagePercent(row.usedCbm, row.capacityCbm) >= 90 ? 'exception' : undefined"
            />
          </template>
        </el-table-column>
        <el-table-column label="状态" width="90">
          <template #default="{ row }">
            <el-tag :type="row.status === 'active' ? 'success' : 'info'" size="small" effect="plain">
              {{ row.status === 'active' ? '启用' : '停用' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column v-if="canWrite" label="操作" width="90" fixed="right">
          <template #default="{ row }">
            <el-button link type="primary" @click="openSlotEdit(row)">编辑</el-button>
          </template>
        </el-table-column>
        <template #empty>
          <el-empty description="该仓库暂无库位" />
        </template>
      </el-table>
    </el-card>

    <el-dialog
      v-model="warehouseDialogVisible"
      :title="warehouseEditing ? '编辑仓库' : '新建仓库'"
      width="520px"
      :close-on-click-modal="false"
    >
      <el-form ref="warehouseFormRef" :model="warehouseForm" :rules="warehouseRules" label-width="90px">
        <el-form-item label="仓库编码" prop="code">
          <el-input
            v-model="warehouseForm.code"
            :disabled="!!warehouseEditing"
            placeholder="如 WH01"
            maxlength="32"
          />
        </el-form-item>
        <el-form-item label="仓库名称" prop="name">
          <el-input v-model="warehouseForm.name" placeholder="请输入仓库名称" maxlength="64" />
        </el-form-item>
        <el-form-item label="地址">
          <el-input v-model="warehouseForm.address" placeholder="选填" maxlength="128" />
        </el-form-item>
        <el-form-item v-if="warehouseEditing" label="状态">
          <el-radio-group v-model="warehouseStatus">
            <el-radio value="active">启用</el-radio>
            <el-radio value="disabled">停用</el-radio>
          </el-radio-group>
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="warehouseDialogVisible = false">取消</el-button>
          <el-button type="primary" :loading="warehouseSubmitting" @click="submitWarehouse">保存</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog
      v-model="slotDialogVisible"
      :title="slotEditing ? '编辑库位' : '新建库位'"
      width="520px"
      :close-on-click-modal="false"
    >
      <el-form ref="slotFormRef" :model="slotForm" :rules="slotRules" label-width="110px">
        <el-form-item label="库位编码" prop="code">
          <el-input v-model="slotForm.code" :disabled="!!slotEditing" placeholder="如 A-01" maxlength="32" />
        </el-form-item>
        <el-form-item label="容量（m³）" prop="capacityCbm">
          <el-input-number v-model="slotForm.capacityCbm" :min="0.001" :precision="3" :step="1" />
        </el-form-item>
        <el-form-item label="承重（吨）" prop="maxWeightTon">
          <el-input-number v-model="slotForm.maxWeightTon" :min="0.001" :precision="3" :step="1" />
        </el-form-item>
        <el-form-item v-if="slotEditing" label="状态">
          <el-radio-group v-model="slotStatus">
            <el-radio value="active">启用</el-radio>
            <el-radio value="disabled">停用</el-radio>
          </el-radio-group>
        </el-form-item>
      </el-form>
      <p v-if="slotEditing" class="form-tip">容量与承重不能小于当前占用：{{ measure(slotEditing.usedCbm) }} m³ / {{ measure(slotEditing.usedWeightTon) }} 吨。</p>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="slotDialogVisible = false">取消</el-button>
          <el-button type="primary" :loading="slotSubmitting" @click="submitSlot">保存</el-button>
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
  createSlot,
  createWarehouse,
  listWarehouseSlots,
  listWarehouses,
  updateSlot,
  updateWarehouse,
  type Slot,
  type SlotInput,
  type Warehouse,
  type WarehouseInput
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage, measure, usagePercent } from '../utils/format'

const canWrite = computed(() => hasPermission('warehouse:write'))

const warehouses = ref<Warehouse[]>([])
const warehouseTotal = ref(0)
const warehousePage = ref(1)
const warehousePageSize = ref(10)
const warehouseKeyword = ref('')
const warehouseLoading = ref(false)
const warehouseError = ref('')
const selectedWarehouse = ref<Warehouse | null>(null)

const slots = ref<Slot[]>([])
const slotLoading = ref(false)
const slotError = ref('')

const warehouseDialogVisible = ref(false)
const warehouseEditing = ref<Warehouse | null>(null)
const warehouseSubmitting = ref(false)
const warehouseFormRef = ref<FormInstance>()
const warehouseStatus = ref('active')
const warehouseForm = reactive<WarehouseInput>({ code: '', name: '', address: '' })

const warehouseRules: FormRules = {
  code: [{ required: true, message: '请输入仓库编码', trigger: 'blur' }],
  name: [{ required: true, message: '请输入仓库名称', trigger: 'blur' }]
}

const slotDialogVisible = ref(false)
const slotEditing = ref<Slot | null>(null)
const slotSubmitting = ref(false)
const slotFormRef = ref<FormInstance>()
const slotStatus = ref('active')
const slotForm = reactive<SlotInput>({ code: '', capacityCbm: 100, maxWeightTon: 50 })

const slotRules: FormRules = {
  code: [{ required: true, message: '请输入库位编码', trigger: 'blur' }],
  capacityCbm: [{ required: true, message: '请输入容量', trigger: 'blur' }],
  maxWeightTon: [{ required: true, message: '请输入承重', trigger: 'blur' }]
}

async function loadWarehouses() {
  warehouseLoading.value = true
  warehouseError.value = ''
  try {
    const result = await listWarehouses({
      page: warehousePage.value,
      pageSize: warehousePageSize.value,
      keyword: warehouseKeyword.value.trim()
    })
    warehouses.value = result.items
    warehouseTotal.value = result.total
    if (!selectedWarehouse.value && result.items.length > 0) {
      selectedWarehouse.value = result.items[0]
      await loadSlots()
    }
  } catch (e) {
    warehouses.value = []
    warehouseTotal.value = 0
    warehouseError.value = errorMessage(e, '仓库列表加载失败')
    ElMessage.error(warehouseError.value)
  } finally {
    warehouseLoading.value = false
  }
}

async function loadSlots() {
  if (!selectedWarehouse.value) {
    slots.value = []
    return
  }
  slotLoading.value = true
  slotError.value = ''
  try {
    slots.value = await listWarehouseSlots(selectedWarehouse.value.id)
  } catch (e) {
    slots.value = []
    slotError.value = errorMessage(e, '库位加载失败')
    ElMessage.error(slotError.value)
  } finally {
    slotLoading.value = false
  }
}

function onWarehouseSearch() {
  warehousePage.value = 1
  void loadWarehouses()
}

function onWarehousePageChange(value: number) {
  warehousePage.value = value
  void loadWarehouses()
}

function onWarehouseSelect(row: Warehouse | null) {
  if (!row) return
  if (selectedWarehouse.value?.id === row.id) return
  selectedWarehouse.value = row
  void loadSlots()
}

function openWarehouseCreate() {
  warehouseEditing.value = null
  warehouseForm.code = ''
  warehouseForm.name = ''
  warehouseForm.address = ''
  warehouseFormRef.value?.clearValidate()
  warehouseDialogVisible.value = true
}

function openWarehouseEdit(row: Warehouse) {
  warehouseEditing.value = row
  warehouseForm.code = row.code
  warehouseForm.name = row.name
  warehouseForm.address = row.address
  warehouseStatus.value = row.status
  warehouseFormRef.value?.clearValidate()
  warehouseDialogVisible.value = true
}

async function submitWarehouse() {
  if (!warehouseFormRef.value) return
  const valid = await warehouseFormRef.value.validate().catch(() => false)
  if (!valid) return
  warehouseSubmitting.value = true
  try {
    if (warehouseEditing.value) {
      await updateWarehouse(warehouseEditing.value.id, {
        name: warehouseForm.name,
        address: warehouseForm.address,
        status: warehouseStatus.value
      })
      ElMessage.success('仓库已更新')
    } else {
      await createWarehouse({ ...warehouseForm })
      ElMessage.success('仓库已创建')
    }
    warehouseDialogVisible.value = false
    await loadWarehouses()
    if (selectedWarehouse.value) await loadSlots()
  } catch (e) {
    ElMessage.error(errorMessage(e, '保存失败'))
  } finally {
    warehouseSubmitting.value = false
  }
}

function openSlotCreate() {
  slotEditing.value = null
  slotForm.code = ''
  slotForm.capacityCbm = 100
  slotForm.maxWeightTon = 50
  slotFormRef.value?.clearValidate()
  slotDialogVisible.value = true
}

function openSlotEdit(row: Slot) {
  slotEditing.value = row
  slotForm.code = row.code
  slotForm.capacityCbm = row.capacityCbm
  slotForm.maxWeightTon = row.maxWeightTon
  slotStatus.value = row.status
  slotFormRef.value?.clearValidate()
  slotDialogVisible.value = true
}

async function submitSlot() {
  if (!slotFormRef.value || !selectedWarehouse.value) return
  const valid = await slotFormRef.value.validate().catch(() => false)
  if (!valid) return
  slotSubmitting.value = true
  try {
    if (slotEditing.value) {
      await updateSlot(slotEditing.value.id, {
        capacityCbm: slotForm.capacityCbm,
        maxWeightTon: slotForm.maxWeightTon,
        status: slotStatus.value
      })
      ElMessage.success('库位已更新')
    } else {
      await createSlot(selectedWarehouse.value.id, { ...slotForm })
      ElMessage.success('库位已创建')
    }
    slotDialogVisible.value = false
    await loadSlots()
    await loadWarehouses()
  } catch (e) {
    ElMessage.error(errorMessage(e, '保存失败'))
  } finally {
    slotSubmitting.value = false
  }
}

onMounted(loadWarehouses)
</script>
