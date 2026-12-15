<template>
  <div>
    <div class="page-head">
      <div>
        <h1>盘点记录</h1>
        <p class="muted">新建盘点即锁定仓库禁止出入库，录入实盘箱数完成后自动回写批次与库位占用。</p>
      </div>
      <el-button type="primary" @click="openCreate">新建盘点</el-button>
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
          placeholder="盘点单号 / 仓库名称"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
        <el-button type="primary" plain @click="onSearch">搜索</el-button>
        <el-button @click="onReset">重置</el-button>
        <span class="spacer" />
        <span class="muted">共 {{ total }} 条盘点单</span>
      </div>

      <el-table v-loading="loading" :data="rows" border stripe>
        <el-table-column prop="stocktakeNo" label="盘点单号" width="175" />
        <el-table-column prop="warehouseName" label="仓库" min-width="150" show-overflow-tooltip />
        <el-table-column label="状态" width="100">
          <template #default="{ row }">
            <el-tag :type="statusTag(row.status)" size="small" effect="plain">
              {{ statusLabel(row.status) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="itemCount" label="明细数" width="90" align="right" />
        <el-table-column prop="note" label="备注" min-width="160" show-overflow-tooltip />
        <el-table-column label="锁定时间" width="170">
          <template #default="{ row }">{{ dateTime(row.lockedAt) }}</template>
        </el-table-column>
        <el-table-column label="完成时间" width="170">
          <template #default="{ row }">{{ dateTime(row.finishedAt) }}</template>
        </el-table-column>
        <el-table-column label="操作" width="150" fixed="right">
          <template #default="{ row }">
            <el-button link type="primary" @click="openDetail(row.id)">详情</el-button>
            <el-button
              link
              type="danger"
              :disabled="row.status === 'void'"
              @click="voidOne(row)"
            >
              作废
            </el-button>
          </template>
        </el-table-column>
        <template #empty>
          <el-empty description="暂无盘点单" />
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
    </el-card>

    <el-dialog v-model="createVisible" title="新建盘点" width="520px" :close-on-click-modal="false">
      <el-alert
        type="warning"
        :closable="false"
        show-icon
        title="创建后该仓库立即进入盘点锁定状态，禁止出入库操作。"
        class="page-alert"
      />
      <el-form ref="createFormRef" :model="createForm" :rules="createRules" label-width="90px">
        <el-form-item label="仓库" prop="warehouseId">
          <el-select v-model="createForm.warehouseId" placeholder="请选择仓库" filterable style="width: 100%">
            <el-option
              v-for="item in warehouses"
              :key="item.id"
              :label="`${item.code} · ${item.name}`"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="备注">
          <el-input
            v-model="createForm.note"
            type="textarea"
            :rows="2"
            maxlength="128"
            show-word-limit
            placeholder="选填"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="createVisible = false">取消</el-button>
          <el-button type="primary" :loading="creating" @click="submitCreate">创建并锁定</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog v-model="detailVisible" title="盘点详情" width="960px" top="6vh">
      <div v-if="detailLoading" v-loading="true" style="height: 180px" />
      <template v-else-if="detail">
        <el-descriptions :column="3" border size="small" class="page-alert">
          <el-descriptions-item label="盘点单号">{{ detail.stocktakeNo }}</el-descriptions-item>
          <el-descriptions-item label="仓库">{{ detail.warehouseName }}</el-descriptions-item>
          <el-descriptions-item label="状态">{{ statusLabel(detail.status) }}</el-descriptions-item>
          <el-descriptions-item label="锁定时间">{{ dateTime(detail.lockedAt) }}</el-descriptions-item>
          <el-descriptions-item label="完成时间">{{ dateTime(detail.finishedAt) }}</el-descriptions-item>
          <el-descriptions-item label="备注">{{ detail.note || '-' }}</el-descriptions-item>
        </el-descriptions>

        <el-table :data="detail.items" border size="small" max-height="380">
          <el-table-column prop="batchNo" label="批次号" width="165" />
          <el-table-column prop="productName" label="品名" min-width="110" show-overflow-tooltip />
          <el-table-column prop="containerNo" label="柜号" min-width="120" show-overflow-tooltip />
          <el-table-column prop="bookBoxes" label="账面箱数" width="95" align="right" />
          <el-table-column label="实盘箱数" width="150">
            <template #default="{ row }">
              <el-input-number
                v-if="detail?.status === 'locked'"
                v-model="row.actualBoxes"
                :min="0"
                :step="1"
                :precision="0"
                size="small"
                controls-position="right"
              />
              <span v-else>{{ row.actualBoxes }}</span>
            </template>
          </el-table-column>
          <el-table-column label="差异箱数" width="95" align="right">
            <template #default="{ row }">
              <span :class="row.actualBoxes - row.bookBoxes === 0 ? '' : 'diff-text'">
                {{ row.actualBoxes - row.bookBoxes }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="账面体积" width="105" align="right">
            <template #default="{ row }">{{ measure(row.bookCbm) }}</template>
          </el-table-column>
          <el-table-column label="实盘体积" width="105" align="right">
            <template #default="{ row }">{{ measure(row.actualCbm) }}</template>
          </el-table-column>
          <el-table-column label="差异体积" width="105" align="right">
            <template #default="{ row }">{{ measure(row.actualCbm - row.bookCbm) }}</template>
          </el-table-column>
          <template #empty>
            <el-empty description="该盘点单没有明细" />
          </template>
        </el-table>
      </template>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="detailVisible = false">关闭</el-button>
          <el-button
            v-if="detail?.status === 'locked'"
            type="primary"
            :loading="finishing"
            @click="finish"
          >
            完成盘点
          </el-button>
        </div>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import type { FormInstance, FormRules } from 'element-plus'
import {
  createStocktake,
  finishStocktake,
  getStocktake,
  listStocktakes,
  listWarehouses,
  voidStocktake,
  type Stocktake,
  type StocktakeDetail,
  type Warehouse
} from '../api/business'
import { dateTime, errorMessage, measure } from '../utils/format'

const rows = ref<Stocktake[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(10)
const keyword = ref('')
const loading = ref(false)
const error = ref('')

const warehouses = ref<Warehouse[]>([])

const createVisible = ref(false)
const creating = ref(false)
const createFormRef = ref<FormInstance>()
const createForm = reactive<{ warehouseId: number | undefined; note: string }>({
  warehouseId: undefined,
  note: ''
})
const createRules: FormRules = {
  warehouseId: [{ required: true, message: '请选择仓库', trigger: 'change' }]
}

const detailVisible = ref(false)
const detailLoading = ref(false)
const detail = ref<StocktakeDetail | null>(null)
const finishing = ref(false)

function statusLabel(status: string): string {
  switch (status) {
    case 'locked':
      return '锁定中'
    case 'finished':
      return '已完成'
    case 'void':
      return '已作废'
    default:
      return status
  }
}

function statusTag(status: string): 'warning' | 'success' | 'danger' | 'info' {
  switch (status) {
    case 'locked':
      return 'warning'
    case 'finished':
      return 'success'
    case 'void':
      return 'danger'
    default:
      return 'info'
  }
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listStocktakes({
      page: page.value,
      pageSize: pageSize.value,
      keyword: keyword.value.trim()
    })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    error.value = errorMessage(e, '盘点单加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
  }
}

async function loadWarehouseOptions() {
  try {
    const result = await listWarehouses({ page: 1, pageSize: 100 })
    warehouses.value = result.items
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

function openCreate() {
  createForm.warehouseId = undefined
  createForm.note = ''
  createFormRef.value?.clearValidate()
  createVisible.value = true
}

async function submitCreate() {
  if (!createFormRef.value) return
  const valid = await createFormRef.value.validate().catch(() => false)
  if (!valid) return
  if (!createForm.warehouseId) return
  creating.value = true
  try {
    const result = await createStocktake({
      warehouseId: createForm.warehouseId,
      note: createForm.note
    })
    ElMessage.success(`盘点单 ${result.stocktakeNo} 已创建并锁定仓库`)
    createVisible.value = false
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '创建盘点单失败'))
  } finally {
    creating.value = false
  }
}

async function openDetail(id: number) {
  detailVisible.value = true
  detailLoading.value = true
  detail.value = null
  try {
    detail.value = await getStocktake(id)
  } catch (e) {
    ElMessage.error(errorMessage(e, '盘点详情加载失败'))
  } finally {
    detailLoading.value = false
  }
}

async function finish() {
  if (!detail.value) return
  try {
    await ElMessageBox.confirm(
      `确认完成盘点单「${detail.value.stocktakeNo}」？差异将回写批次库存。`,
      '完成盘点',
      { type: 'warning', confirmButtonText: '确认完成', cancelButtonText: '取消' }
    )
  } catch {
    return
  }
  finishing.value = true
  try {
    const items = detail.value.items.map((item) => ({
      batchId: item.batchId,
      actualBoxes: item.actualBoxes
    }))
    detail.value = await finishStocktake(detail.value.id, items)
    ElMessage.success('盘点已完成')
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '完成盘点失败'))
  } finally {
    finishing.value = false
  }
}

async function voidOne(row: Stocktake) {
  try {
    await ElMessageBox.confirm(`确认作废盘点单「${row.stocktakeNo}」？`, '作废盘点单', {
      type: 'warning',
      confirmButtonText: '作废',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }
  try {
    await voidStocktake(row.id)
    ElMessage.success('盘点单已作废')
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '作废失败'))
  }
}

onMounted(() => {
  void loadWarehouseOptions()
  void load()
})
</script>

<style scoped>
.diff-text {
  color: #dc2626;
  font-weight: 600;
}
</style>
