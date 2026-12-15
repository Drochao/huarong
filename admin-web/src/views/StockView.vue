<template>
  <div>
    <div class="page-head">
      <div>
        <h1>库存查询</h1>
        <p class="muted">按客户、品名、仓库、库位与关键字筛选在库批次，汇总口径与列表筛选一致。</p>
      </div>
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

    <div class="summary-bar">
      <div class="summary-item">
        <span class="summary-label">总箱数</span>
        <strong>{{ summary?.totalBoxes ?? 0 }}</strong>
      </div>
      <div class="summary-item">
        <span class="summary-label">总体积（m³）</span>
        <strong>{{ measure(summary?.totalCbm) }}</strong>
      </div>
      <div class="summary-item">
        <span class="summary-label">总重量（吨）</span>
        <strong>{{ measure(summary?.totalWeightTon) }}</strong>
      </div>
      <div class="summary-item">
        <span class="summary-label">批次数</span>
        <strong>{{ summary?.batches ?? 0 }}</strong>
      </div>
    </div>

    <el-card shadow="never" class="panel-card">
      <div class="filters">
        <el-select v-model="filters.customerId" placeholder="全部客户" clearable filterable style="width: 180px">
          <el-option
            v-for="item in customers"
            :key="item.id"
            :label="item.name"
            :value="item.id"
          />
        </el-select>
        <el-select v-model="filters.productId" placeholder="全部品名" clearable filterable style="width: 180px">
          <el-option
            v-for="item in products"
            :key="item.id"
            :label="item.name"
            :value="item.id"
          />
        </el-select>
        <el-select
          v-model="filters.warehouseId"
          placeholder="全部仓库"
          clearable
          filterable
          style="width: 170px"
          @change="onWarehouseChange"
        >
          <el-option
            v-for="item in warehouses"
            :key="item.id"
            :label="`${item.code} · ${item.name}`"
            :value="item.id"
          />
        </el-select>
        <el-select
          v-model="filters.slotId"
          placeholder="全部库位"
          clearable
          :disabled="!filters.warehouseId"
          style="width: 150px"
        >
          <el-option v-for="item in slotOptions" :key="item.id" :label="item.code" :value="item.id" />
        </el-select>
        <el-input
          v-model="filters.keyword"
          placeholder="柜号 / 批次号 / 唛头"
          clearable
          class="filter-wide"
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
        <el-button type="primary" plain @click="onSearch">查询</el-button>
        <el-button @click="onReset">重置</el-button>
      </div>

      <el-table v-loading="loading" :data="rows" border stripe>
        <el-table-column prop="batchNo" label="批次号" width="170" />
        <el-table-column prop="customerName" label="客户" min-width="130" show-overflow-tooltip />
        <el-table-column prop="productName" label="品名" min-width="120" show-overflow-tooltip />
        <el-table-column label="仓库/库位" width="150">
          <template #default="{ row }">{{ row.warehouseCode }} / {{ row.slotCode }}</template>
        </el-table-column>
        <el-table-column prop="containerNo" label="柜号" min-width="130" show-overflow-tooltip />
        <el-table-column prop="markNo" label="唛头" min-width="110" show-overflow-tooltip />
        <el-table-column label="剩余箱数" width="100" align="right">
          <template #default="{ row }">{{ row.remainingBoxes }}</template>
        </el-table-column>
        <el-table-column label="剩余体积" width="110" align="right">
          <template #default="{ row }">{{ measure(row.remainingCbm) }}</template>
        </el-table-column>
        <el-table-column label="剩余重量" width="110" align="right">
          <template #default="{ row }">{{ measure(row.remainingWeightTon) }}</template>
        </el-table-column>
        <el-table-column label="单价" width="90" align="right">
          <template #default="{ row }">{{ money(row.unitPrice) }}</template>
        </el-table-column>
        <el-table-column prop="freeDays" label="免租天数" width="95" align="right" />
        <el-table-column prop="inboundAt" label="入库日期" width="115" />
        <template #empty>
          <el-empty description="没有符合条件的在库批次" />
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
  </div>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import {
  listCustomers,
  listProducts,
  listStock,
  listWarehouseSlots,
  listWarehouses,
  type Customer,
  type Product,
  type Slot,
  type StockRow,
  type StockSummary,
  type Warehouse
} from '../api/business'
import { errorMessage, measure, money } from '../utils/format'

const rows = ref<StockRow[]>([])
const summary = ref<StockSummary | null>(null)
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const loading = ref(false)
const error = ref('')

const customers = ref<Customer[]>([])
const products = ref<Product[]>([])
const warehouses = ref<Warehouse[]>([])
const slotOptions = ref<Slot[]>([])

const filters = reactive<{
  customerId: number | undefined
  productId: number | undefined
  warehouseId: number | undefined
  slotId: number | undefined
  keyword: string
}>({
  customerId: undefined,
  productId: undefined,
  warehouseId: undefined,
  slotId: undefined,
  keyword: ''
})

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await listStock({
      page: page.value,
      pageSize: pageSize.value,
      customerId: filters.customerId,
      productId: filters.productId,
      warehouseId: filters.warehouseId,
      slotId: filters.slotId,
      keyword: filters.keyword.trim()
    })
    rows.value = result.items
    total.value = result.total
    summary.value = result.summary
  } catch (e) {
    rows.value = []
    total.value = 0
    summary.value = null
    error.value = errorMessage(e, '库存加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
  }
}

async function loadOptions() {
  try {
    const [customerPage, productPage, warehousePage] = await Promise.all([
      listCustomers({ page: 1, pageSize: 100 }),
      listProducts({ page: 1, pageSize: 100 }),
      listWarehouses({ page: 1, pageSize: 100 })
    ])
    customers.value = customerPage.items
    products.value = productPage.items
    warehouses.value = warehousePage.items
  } catch (e) {
    ElMessage.error(errorMessage(e, '筛选下拉加载失败'))
  }
}

async function onWarehouseChange() {
  filters.slotId = undefined
  slotOptions.value = []
  if (!filters.warehouseId) return
  try {
    slotOptions.value = await listWarehouseSlots(filters.warehouseId)
  } catch (e) {
    ElMessage.error(errorMessage(e, '库位加载失败'))
  }
}

function onSearch() {
  page.value = 1
  void load()
}

function onReset() {
  filters.customerId = undefined
  filters.productId = undefined
  filters.warehouseId = undefined
  filters.slotId = undefined
  filters.keyword = ''
  slotOptions.value = []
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

onMounted(() => {
  void loadOptions()
  void load()
})
</script>
