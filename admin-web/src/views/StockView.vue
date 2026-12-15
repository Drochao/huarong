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

    <div class="kpis">
      <div class="kpi">
        <div class="lb">总箱数</div>
        <div class="val">{{ summary?.totalBoxes ?? 0 }}<small>箱</small></div>
        <div class="sub">当前筛选口径合计</div>
      </div>
      <div class="kpi">
        <div class="lb">总体积</div>
        <div class="val">{{ measure(summary?.totalCbm) }}<small>m³</small></div>
        <div class="sub">剩余体积汇总</div>
      </div>
      <div class="kpi">
        <div class="lb">总重量</div>
        <div class="val">{{ measure(summary?.totalWeightTon) }}<small>吨</small></div>
        <div class="sub">剩余重量汇总</div>
      </div>
      <div class="kpi">
        <div class="lb">批次数</div>
        <div class="val">{{ summary?.batches ?? 0 }}<small>笔</small></div>
        <div class="sub">符合筛选的在库批次</div>
      </div>
    </div>

    <div class="toolbar">
      <el-select v-model="filters.customerId" placeholder="全部客户" clearable filterable style="width: 160px">
        <el-option
          v-for="item in customers"
          :key="item.id"
          :label="item.name"
          :value="item.id"
        />
      </el-select>
      <el-select v-model="filters.productId" placeholder="全部品名" clearable filterable style="width: 160px">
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
        style="width: 160px"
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
        style="width: 140px"
      >
        <el-option v-for="item in slotOptions" :key="item.id" :label="item.code" :value="item.id" />
      </el-select>
      <el-select v-model="filters.salespersonId" placeholder="全部业务员" clearable filterable style="width: 150px">
        <el-option v-for="item in salespersons" :key="item.id" :label="item.name" :value="item.id" />
      </el-select>
      <el-select v-model="filters.markId" placeholder="全部唛头" clearable filterable style="width: 140px">
        <el-option v-for="item in marks" :key="item.id" :label="item.shortCode" :value="item.id" />
      </el-select>
      <div class="search">
        <el-input
          v-model="filters.keyword"
          placeholder="柜号 / 批次号 / 唛头"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
      </div>
      <el-button type="primary" @click="onSearch">查询</el-button>
      <el-button @click="onReset">重置</el-button>
      <span class="grow" />
      <span class="note">共 {{ total }} 条</span>
    </div>

    <div class="card">
      <div class="card-b flush">
        <div class="table-scroll">
          <el-table v-loading="loading" :data="rows" scrollbar-always-on>
            <el-table-column prop="batchNo" label="批次" width="136" class-name="mono nowrap" />
            <el-table-column label="仓库" width="108">
              <template #default="{ row }">
                <span style="white-space: nowrap">
                  <span class="wh-tag">{{ row.warehouseCode }}</span>
                  <span class="muted"> {{ row.slotCode }}</span>
                </span>
              </template>
            </el-table-column>
            <el-table-column prop="customerName" label="客户" min-width="88" show-overflow-tooltip />
            <el-table-column prop="productName" label="品名" min-width="80" show-overflow-tooltip />
            <el-table-column prop="containerNo" label="柜号" min-width="96" class-name="mono nowrap" show-overflow-tooltip />
            <el-table-column prop="markNo" label="唛头" min-width="64" show-overflow-tooltip />
            <el-table-column label="剩余箱数" width="66" align="right" class-name="num">
              <template #default="{ row }">{{ row.remainingBoxes }}</template>
            </el-table-column>
            <el-table-column label="剩余体积" width="74" align="right" class-name="num">
              <template #default="{ row }">{{ measure(row.remainingCbm) }}</template>
            </el-table-column>
            <el-table-column label="剩余重量" width="74" align="right" class-name="num">
              <template #default="{ row }">{{ measure(row.remainingWeightTon) }}</template>
            </el-table-column>
            <el-table-column label="单价" width="60" align="right" class-name="num">
              <template #default="{ row }">{{ money(row.unitPrice) }}</template>
            </el-table-column>
            <el-table-column prop="freeDays" label="免租天数" width="68" align="right" class-name="num" />
            <el-table-column prop="inboundAt" label="入库日期" width="96" class-name="mono nowrap" />
            <template #empty>
              <div class="empty"><b>暂无数据</b>换个筛选条件试试</div>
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
    </div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import {
  listCustomers,
  listMarks,
  listProducts,
  listSalespersons,
  listStock,
  listWarehouseSlots,
  listWarehouses,
  type Customer,
  type Mark,
  type Product,
  type Salesperson,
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
const salespersons = ref<Salesperson[]>([])
const marks = ref<Mark[]>([])

const filters = reactive<{
  customerId: number | undefined
  productId: number | undefined
  warehouseId: number | undefined
  slotId: number | undefined
  salespersonId: number | undefined
  markId: number | undefined
  keyword: string
}>({
  customerId: undefined,
  productId: undefined,
  warehouseId: undefined,
  slotId: undefined,
  salespersonId: undefined,
  markId: undefined,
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
      salespersonId: filters.salespersonId,
      markId: filters.markId,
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
    const [customerPage, productPage, warehousePage, salespersonPage, markPage] = await Promise.all([
      listCustomers({ page: 1, pageSize: 100 }),
      listProducts({ page: 1, pageSize: 100 }),
      listWarehouses({ page: 1, pageSize: 100 }),
      listSalespersons({ page: 1, pageSize: 100 }),
      listMarks({ page: 1, pageSize: 100 })
    ])
    customers.value = customerPage.items
    products.value = productPage.items
    warehouses.value = warehousePage.items
    salespersons.value = salespersonPage.items
    marks.value = markPage.items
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
  filters.salespersonId = undefined
  filters.markId = undefined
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
