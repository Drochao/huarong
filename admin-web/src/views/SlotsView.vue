<template>
  <div>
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

    <div class="toolbar">
      <div class="search">
        <el-input
          v-model="warehouseKeyword"
          placeholder="编码 / 名称 / 地址"
          clearable
          @keyup.enter="onWarehouseSearch"
          @clear="onWarehouseSearch"
        />
      </div>
      <el-button @click="onWarehouseSearch">搜索</el-button>
      <span class="grow" />
      <span class="note">共 {{ warehouseTotal }} 个仓库</span>
      <el-button v-if="canWriteWarehouse" type="primary" @click="openWarehouseCreate">新建仓库</el-button>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>仓库</h2>
        <span class="hint">点击卡片选中仓库，下方查看该仓库库位占用</span>
      </div>
      <div v-loading="warehouseLoading" class="card-b">
        <div v-if="warehouses.length" class="wh-cards">
          <div
            v-for="item in warehouses"
            :key="item.id"
            class="wh-card"
            :class="{ off: item.status !== 'active', on: selectedWarehouse?.id === item.id }"
            @click="onWarehouseSelect(item)"
          >
            <div class="code">
              {{ item.name }}
              <span class="wh-code">{{ item.code }}</span>
              <span class="pill" :class="item.status === 'active' ? 'ok' : 'mute'">
                {{ item.status === 'active' ? '启用' : '停用' }}
              </span>
            </div>
            <div class="addr">{{ item.address || '—' }}</div>
            <div class="stat">
              <div><b>{{ item.slotCount }}</b>库位数</div>
              <div><b>{{ item.remainingSlots }}</b>剩余位</div>
              <div><b>{{ measure(item.availableCbm) }}</b>可用 m³</div>
            </div>
            <div class="act">
              <el-button v-if="canWriteWarehouse" size="small" @click.stop="openWarehouseEdit(item)">编辑</el-button>
            </div>
          </div>
        </div>
        <div v-else class="empty"><b>暂无数据</b>换个筛选条件试试</div>
      </div>
      <div class="pager">
        <el-pagination
          layout="total, prev, pager, next"
          :total="warehouseTotal"
          :current-page="warehousePage"
          :page-size="warehousePageSize"
          @current-change="onWarehousePageChange"
        />
      </div>
    </div>

    <div class="toolbar">
      <span class="note">库位按仓 / 区 / 位维护，体积上限按方数、承重上限按吨填。</span>
      <span class="grow" />
      <span v-if="selectedWarehouse" class="note">共 {{ slots.length }} 个库位</span>
      <el-button
        v-if="canWriteSlot && selectedWarehouse"
        type="primary"
        @click="openSlotCreate"
      >
        新建库位
      </el-button>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>库位</h2>
        <span v-if="selectedWarehouse" class="hint">
          {{ selectedWarehouse.name }}（{{ selectedWarehouse.code }}）
        </span>
        <span v-else class="hint">请先选择仓库</span>
      </div>
      <div class="card-b flush">
        <div v-if="!selectedWarehouse" class="empty"><b>请选择仓库</b>点击上方仓库卡片查看库位</div>
        <el-table v-else v-loading="slotLoading" :data="slots">
          <el-table-column label="库位" width="120">
            <template #default="{ row }">
              <b>{{ row.code }}</b>
            </template>
          </el-table-column>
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
              <div class="bar-cell">
                <div class="bar-track">
                  <div
                    class="bar-fill"
                    :style="{ width: usagePercent(row.usedCbm, row.capacityCbm) + '%' }"
                  />
                </div>
                <span>{{ usagePercent(row.usedCbm, row.capacityCbm) }}%</span>
              </div>
            </template>
          </el-table-column>
          <el-table-column label="状态" width="90">
            <template #default="{ row }">
              <span class="pill" :class="row.status === 'active' ? 'ok' : 'mute'">
                {{ row.status === 'active' ? '启用' : '停用' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column v-if="canWriteSlot" label="操作" width="90" fixed="right">
            <template #default="{ row }">
              <el-button link type="primary" @click="openSlotEdit(row)">编辑</el-button>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无数据</b>该仓库还没有库位</div>
          </template>
        </el-table>
      </div>
    </div>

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

const canWriteWarehouse = computed(() => hasPermission('warehouse:write'))
const canWriteSlot = computed(() => hasPermission('slot:write'))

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

<style scoped>
.wh-cards {
  margin-bottom: 0;
}

.wh-card {
  cursor: pointer;
  transition: border-color 0.15s ease, box-shadow 0.15s ease;
}

.wh-card.on {
  border-color: var(--brand);
  box-shadow: 0 0 0 2px var(--brand-soft);
}

.wh-code {
  font-size: 11px;
  font-weight: 500;
  color: var(--ink-3);
}

.wh-card .code .pill {
  font-size: 10px;
  margin-left: 4px;
}
</style>
