<template>
  <div>
    <div class="toolbar">
      <span class="note">
        选择在库批次办理出库，体积留空时按箱数比例自动折算，仓租由后端按费率计算。
      </span>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>新建出库单</h2>
        <span class="hint">默认整批出库，出库箱数不允许超过剩余箱数</span>
      </div>
      <div class="card-b">
        <el-form
          ref="formRef"
          :model="form"
          :rules="rules"
          label-width="110px"
          style="max-width: 720px"
        >
          <el-form-item label="在库批次" prop="batchId">
            <el-select
              v-model="form.batchId"
              placeholder="搜索批次号 / 柜号 / 唛头"
              filterable
              remote
              clearable
              :remote-method="searchBatches"
              :loading="batchLoading"
              style="width: 100%"
              @change="onBatchChange"
            >
              <el-option
                v-for="item in batchOptions"
                :key="item.id"
                :label="`${item.batchNo} · ${item.customerName} · ${item.productName} · 余 ${item.remainingBoxes} 箱`"
                :value="item.id"
              />
            </el-select>
            <span v-if="selectedBatch" class="form-tip">
              剩余 {{ selectedBatch.remainingBoxes }} 箱 / {{ measure(selectedBatch.remainingCbm) }} m³ /
              {{ measure(selectedBatch.remainingWeightTon) }} 吨 · 库位 {{ selectedBatch.slotCode }}
            </span>
          </el-form-item>
          <el-form-item label="出库箱数" prop="boxes">
            <el-input-number
              v-model="form.boxes"
              :min="1"
              :max="selectedBatch?.remainingBoxes ?? undefined"
              :step="1"
              :precision="0"
            />
            <span class="form-tip">默认全部出库，不允许超过剩余箱数</span>
          </el-form-item>
          <el-form-item label="出库体积">
            <el-input-number v-model="form.volumeCbm" :min="0" :step="1" :precision="3" />
            <span class="form-tip">
              留空按比例自动折算
              <template v-if="autoVolume !== null">，预计 {{ measure(autoVolume) }} m³</template>
            </span>
          </el-form-item>
          <el-form-item label="出库日期">
            <el-date-picker
              v-model="form.outAt"
              type="date"
              value-format="YYYY-MM-DD"
              placeholder="默认今天"
              style="width: 100%"
            />
          </el-form-item>
          <el-form-item>
            <el-button type="primary" :loading="submitting" @click="submit">提交出库</el-button>
            <el-button @click="resetForm">清空</el-button>
          </el-form-item>
        </el-form>

        <el-alert
          v-if="result"
          type="success"
          :closable="false"
          show-icon
          title="出库成功"
          style="margin-bottom: 0"
        >
          <el-descriptions :column="3" border size="small" style="margin-top: 8px">
            <el-descriptions-item label="出库单号">{{ result.outNo }}</el-descriptions-item>
            <el-descriptions-item label="批次号">{{ result.batchNo }}</el-descriptions-item>
            <el-descriptions-item label="箱数">{{ result.boxes }}</el-descriptions-item>
            <el-descriptions-item label="体积">{{ measure(result.volumeCbm) }} m³</el-descriptions-item>
            <el-descriptions-item label="重量">{{ measure(result.weightTon) }} 吨</el-descriptions-item>
            <el-descriptions-item label="存放天数">{{ result.days }} 天</el-descriptions-item>
            <el-descriptions-item label="计费天数">{{ result.chargeDays }} 天</el-descriptions-item>
            <el-descriptions-item label="仓租">{{ money(result.rent) }} 元</el-descriptions-item>
            <el-descriptions-item label="部分出库">{{ result.isPartial === 1 ? '是' : '否' }}</el-descriptions-item>
          </el-descriptions>
        </el-alert>
      </div>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>可选批次</h2>
        <span class="hint">在库批次剩余量，可远程搜索后选用</span>
        <span class="grow"></span>
        <span class="hint">{{ batchOptions.length }} 个批次</span>
      </div>
      <div class="card-b flush">
        <el-table v-loading="batchLoading" :data="batchOptions" size="small" max-height="300">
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
          <el-table-column label="剩余箱数" width="100" align="right">
            <template #default="{ row }">{{ row.remainingBoxes }}</template>
          </el-table-column>
          <el-table-column label="剩余体积" width="110" align="right">
            <template #default="{ row }">{{ measure(row.remainingCbm) }}</template>
          </el-table-column>
          <el-table-column label="剩余重量" width="110" align="right">
            <template #default="{ row }">{{ measure(row.remainingWeightTon) }}</template>
          </el-table-column>
          <el-table-column label="操作" width="80">
            <template #default="{ row }">
              <el-button link type="primary" @click="form.batchId = row.id; onBatchChange()">
                选用
              </el-button>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无可选批次</b>调整搜索词或先办理入库</div>
          </template>
        </el-table>
      </div>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>最近出库记录</h2>
        <span class="hint">按出库时间倒序</span>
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
          <el-table-column label="出库单号" width="170">
            <template #default="{ row }">
              <span class="mono">{{ row.outNo }}</span>
            </template>
          </el-table-column>
          <el-table-column label="批次号" width="170">
            <template #default="{ row }">
              <span class="mono">{{ row.batchNo }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="customerName" label="客户" min-width="120" show-overflow-tooltip />
          <el-table-column prop="productName" label="品名" min-width="110" show-overflow-tooltip />
          <el-table-column label="箱数" width="80" align="right">
            <template #default="{ row }">{{ row.boxes }}</template>
          </el-table-column>
          <el-table-column label="体积" width="100" align="right">
            <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
          </el-table-column>
          <el-table-column label="天数/计费" width="110" align="right">
            <template #default="{ row }">{{ row.days }} / {{ row.chargeDays }}</template>
          </el-table-column>
          <el-table-column label="仓租" width="110" align="right">
            <template #default="{ row }">{{ money(row.rent) }}</template>
          </el-table-column>
          <el-table-column label="状态" width="90">
            <template #default="{ row }">
              <span class="pill" :class="row.status === 'confirmed' ? 'ok' : 'mute'">
                {{ row.status === 'confirmed' ? '已确认' : '已作废' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="出库日期" width="115">
            <template #default="{ row }">
              <span class="mono">{{ row.outAt }}</span>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无出库记录</b>提交出库后在此查看明细</div>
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
  createOutbound,
  listOutbound,
  listStock,
  type Outbound,
  type StockRow
} from '../api/business'
import { errorMessage, measure, money, newRequestId, todayText } from '../utils/format'

const formRef = ref<FormInstance>()
const form = reactive<{
  batchId: number | undefined
  boxes: number
  volumeCbm: number | undefined
  outAt: string
}>({
  batchId: undefined,
  boxes: 1,
  volumeCbm: undefined,
  outAt: todayText()
})

const rules: FormRules = {
  batchId: [{ required: true, message: '请选择在库批次', trigger: 'change' }],
  boxes: [
    {
      validator: (_rule: unknown, value: unknown, callback: (error?: Error) => void) => {
        const boxes = Number(value)
        if (!Number.isFinite(boxes) || boxes <= 0) {
          callback(new Error('出库箱数必须大于 0'))
          return
        }
        const remaining = selectedBatch.value?.remainingBoxes ?? 0
        if (remaining > 0 && boxes > remaining) {
          callback(new Error(`出库箱数不能超过剩余 ${remaining} 箱`))
          return
        }
        callback()
      },
      trigger: 'blur'
    }
  ]
}

const batchOptions = ref<StockRow[]>([])
const batchLoading = ref(false)
const submitting = ref(false)
const requestId = ref(newRequestId())
const result = ref<Outbound | null>(null)

const rows = ref<Outbound[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(10)
const listLoading = ref(false)
const listError = ref('')

const selectedBatch = computed(
  () => batchOptions.value.find((item) => item.id === form.batchId) ?? null
)

const autoVolume = computed<number | null>(() => {
  const batch = selectedBatch.value
  if (!batch || batch.remainingBoxes <= 0) return null
  const boxes = Number(form.boxes)
  if (!Number.isFinite(boxes) || boxes <= 0) return null
  return Math.round(((batch.remainingCbm * boxes) / batch.remainingBoxes) * 1000) / 1000
})

async function searchBatches(keyword: string) {
  batchLoading.value = true
  try {
    const response = await listStock({ page: 1, pageSize: 50, keyword: keyword.trim() })
    batchOptions.value = response.items
  } catch (e) {
    batchOptions.value = []
    ElMessage.error(errorMessage(e, '在库批次加载失败'))
  } finally {
    batchLoading.value = false
  }
}

function onBatchChange() {
  const batch = selectedBatch.value
  form.boxes = batch ? batch.remainingBoxes : 1
  form.volumeCbm = undefined
  formRef.value?.clearValidate('boxes')
}

async function loadList() {
  listLoading.value = true
  listError.value = ''
  try {
    const response = await listOutbound({ page: page.value, pageSize: pageSize.value })
    rows.value = response.items
    total.value = response.total
  } catch (e) {
    rows.value = []
    total.value = 0
    listError.value = errorMessage(e, '出库记录加载失败')
    ElMessage.error(listError.value)
  } finally {
    listLoading.value = false
  }
}

function onPageChange(value: number) {
  page.value = value
  void loadList()
}

function resetForm() {
  form.batchId = undefined
  form.boxes = 1
  form.volumeCbm = undefined
  form.outAt = todayText()
  requestId.value = newRequestId()
  result.value = null
  formRef.value?.clearValidate()
}

async function submit() {
  if (!formRef.value) return
  const valid = await formRef.value.validate().catch(() => false)
  if (!valid) return
  if (!form.batchId) return
  const batch = selectedBatch.value
  if (batch && form.boxes > batch.remainingBoxes) {
    ElMessage.error(`出库箱数超过剩余箱数（${batch.remainingBoxes} 箱），不允许超发`)
    return
  }
  submitting.value = true
  try {
    const outbound = await createOutbound({
      batchId: form.batchId,
      boxes: form.boxes,
      volumeCbm: form.volumeCbm ?? undefined,
      outAt: form.outAt || undefined,
      clientRequestId: requestId.value
    })
    result.value = outbound
    ElMessage.success(`出库成功：单号 ${outbound.outNo}，仓租 ${money(outbound.rent)} 元`)
    requestId.value = newRequestId()
    form.batchId = undefined
    form.boxes = 1
    form.volumeCbm = undefined
    await Promise.all([searchBatches(''), loadList()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '出库失败'))
  } finally {
    submitting.value = false
  }
}

onMounted(() => {
  void searchBatches('')
  void loadList()
})
</script>
