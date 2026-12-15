<template>
  <div>
    <div class="page-head">
      <div>
        <h1>明细报表与结算单</h1>
        <p class="muted">按日期、客户、品名与类型查询出入库明细，支持导出 CSV 与客户月度结算单预览。</p>
      </div>
      <div>
        <el-button :loading="exporting" @click="exportCsv">导出 CSV</el-button>
        <el-button type="primary" @click="openSettlement">结算单预览</el-button>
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

    <el-card shadow="never" class="panel-card">
      <div class="filters">
        <el-date-picker
          v-model="dateRange"
          type="daterange"
          value-format="YYYY-MM-DD"
          start-placeholder="开始日期"
          end-placeholder="结束日期"
          style="width: 260px"
        />
        <el-select v-model="filters.customerId" placeholder="全部客户" clearable filterable style="width: 170px">
          <el-option v-for="item in customers" :key="item.id" :label="item.name" :value="item.id" />
        </el-select>
        <el-select v-model="filters.productId" placeholder="全部品名" clearable filterable style="width: 170px">
          <el-option v-for="item in products" :key="item.id" :label="item.name" :value="item.id" />
        </el-select>
        <el-select v-model="filters.type" placeholder="全部类型" clearable style="width: 130px">
          <el-option label="全部类型" value="all" />
          <el-option label="入库" value="in" />
          <el-option label="出库" value="out" />
        </el-select>
        <el-button type="primary" plain @click="onSearch">查询</el-button>
        <el-button @click="onReset">重置</el-button>
      </div>

      <el-table
        v-loading="loading"
        :data="rows"
        border
        stripe
        size="small"
        @sort-change="onSortChange"
      >
        <el-table-column label="类型" width="80">
          <template #default="{ row }">
            <el-tag :type="row.type === 'in' ? 'success' : 'warning'" size="small" effect="plain">
              {{ row.type === 'in' ? '入库' : '出库' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="no" label="单号" width="170" sortable="custom" />
        <el-table-column prop="date" label="日期" width="115" sortable="custom" />
        <el-table-column prop="customerName" label="客户" min-width="130" sortable="custom" show-overflow-tooltip />
        <el-table-column prop="productName" label="品名" min-width="110" sortable="custom" show-overflow-tooltip />
        <el-table-column prop="containerNo" label="柜号" min-width="120" show-overflow-tooltip />
        <el-table-column prop="boxes" label="箱数" width="90" align="right" sortable="custom" />
        <el-table-column prop="volumeCbm" label="体积" width="110" align="right" sortable="custom">
          <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
        </el-table-column>
        <el-table-column label="重量" width="110" align="right">
          <template #default="{ row }">{{ measure(row.weightTon) }}</template>
        </el-table-column>
        <el-table-column prop="amount" label="金额" width="110" align="right" sortable="custom">
          <template #default="{ row }">{{ money(row.amount) }}</template>
        </el-table-column>
        <el-table-column label="状态" width="90">
          <template #default="{ row }">
            <el-tag :type="row.status === 'void' ? 'danger' : 'success'" size="small" effect="plain">
              {{ row.status === 'void' ? '已作废' : '已确认' }}
            </el-tag>
          </template>
        </el-table-column>
        <template #empty>
          <el-empty description="没有符合条件的明细" />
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

    <el-dialog v-model="settlementVisible" title="结算单预览" width="900px" top="5vh">
      <div class="filters no-print">
        <el-select v-model="settlementCustomerId" placeholder="请选择客户" filterable style="width: 220px">
          <el-option
            v-for="item in customers"
            :key="item.id"
            :label="`${item.code} · ${item.name}`"
            :value="item.id"
          />
        </el-select>
        <el-date-picker
          v-model="settlementMonth"
          type="month"
          value-format="YYYY-MM"
          placeholder="选择月份"
          style="width: 150px"
        />
        <el-button type="primary" :loading="settlementLoading" @click="loadSettlement">生成预览</el-button>
        <el-button :disabled="!settlement" @click="printSettlement">打印</el-button>
      </div>

      <el-empty v-if="!settlement && !settlementLoading" description="请选择客户与月份后生成结算单" />

      <div v-else v-loading="settlementLoading" class="settlement">
        <template v-if="settlement">
          <div class="settlement-header">
            <div>
              <h2>华荣仓储 · 结算单</h2>
              <span class="muted">客户：{{ settlement.customerName }} · 结算月份：{{ settlement.month }}</span>
            </div>
            <span class="muted">生成时间：{{ generatedAt }}</span>
          </div>

          <div class="settlement-block">
            <h3>出库仓租明细</h3>
            <el-table :data="settlement.outbounds" border size="small">
              <el-table-column prop="outNo" label="出库单号" width="160" />
              <el-table-column prop="outAt" label="出库日期" width="110" />
              <el-table-column prop="batchNo" label="批次号" width="160" />
              <el-table-column prop="productName" label="品名" min-width="100" />
              <el-table-column prop="boxes" label="箱数" width="80" align="right" />
              <el-table-column label="体积" width="95" align="right">
                <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
              </el-table-column>
              <el-table-column label="天数" width="80" align="right">
                <template #default="{ row }">{{ row.days }}/{{ row.chargeDays }}</template>
              </el-table-column>
              <el-table-column label="仓租" width="105" align="right">
                <template #default="{ row }">{{ money(row.rent) }}</template>
              </el-table-column>
              <template #empty>
                <el-empty description="该月没有出库记录" />
              </template>
            </el-table>
          </div>

          <div class="settlement-block">
            <h3>杂费明细</h3>
            <el-table :data="settlement.fees" border size="small">
              <el-table-column prop="feeNo" label="单号" width="160" />
              <el-table-column prop="feeDate" label="日期" width="110" />
              <el-table-column label="类别" width="80">
                <template #default="{ row }">
                  {{ row.category === 'in' ? '入库' : row.category === 'out' ? '出库' : '其他' }}
                </template>
              </el-table-column>
              <el-table-column prop="item" label="项目" min-width="140" />
              <el-table-column label="金额" width="105" align="right">
                <template #default="{ row }">{{ money(row.amount) }}</template>
              </el-table-column>
              <el-table-column label="收费状态" width="95">
                <template #default="{ row }">{{ row.paid === 1 ? '已收' : '未收' }}</template>
              </el-table-column>
              <template #empty>
                <el-empty description="该月没有杂费记录" />
              </template>
            </el-table>
          </div>

          <div class="settlement-total">
            <span>仓租合计：{{ money(settlement.rentTotal) }} 元</span>
            <span>杂费合计：{{ money(settlement.feeTotal) }} 元</span>
            <span>总计：<strong>{{ money(settlement.total) }} 元</strong></span>
          </div>
        </template>
      </div>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import {
  getReportDetail,
  getSettlement,
  listCustomers,
  listProducts,
  type Customer,
  type Product,
  type ReportRow,
  type Settlement
} from '../api/business'
import { measure, money, monthStartText, monthText, todayText, errorMessage } from '../utils/format'

const rows = ref<ReportRow[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const loading = ref(false)
const error = ref('')
const exporting = ref(false)

const customers = ref<Customer[]>([])
const products = ref<Product[]>([])

const dateRange = ref<[string, string]>([monthStartText(), todayText()])
const filters = reactive<{
  customerId: number | undefined
  productId: number | undefined
  type: string
}>({
  customerId: undefined,
  productId: undefined,
  type: ''
})

const sortField = ref('')
const sortOrder = ref('desc')

const settlementVisible = ref(false)
const settlementLoading = ref(false)
const settlementCustomerId = ref<number | undefined>(undefined)
const settlementMonth = ref(monthText())
const settlement = ref<Settlement | null>(null)
const generatedAt = ref('')

function currentParams() {
  return {
    from: dateRange.value?.[0],
    to: dateRange.value?.[1],
    customerId: filters.customerId,
    productId: filters.productId,
    type: filters.type || undefined,
    sort: sortField.value || undefined,
    order: sortField.value ? sortOrder.value : undefined
  }
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const result = await getReportDetail({ ...currentParams(), page: page.value, pageSize: pageSize.value })
    rows.value = result.items
    total.value = result.total
  } catch (e) {
    rows.value = []
    total.value = 0
    error.value = errorMessage(e, '报表加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
  }
}

async function loadOptions() {
  try {
    const [customerPage, productPage] = await Promise.all([
      listCustomers({ page: 1, pageSize: 100 }),
      listProducts({ page: 1, pageSize: 100 })
    ])
    customers.value = customerPage.items
    products.value = productPage.items
    settlementCustomerId.value = customers.value[0]?.id
  } catch (e) {
    ElMessage.error(errorMessage(e, '客户/品名下拉加载失败'))
  }
}

function onSearch() {
  page.value = 1
  void load()
}

function onReset() {
  dateRange.value = [monthStartText(), todayText()]
  filters.customerId = undefined
  filters.productId = undefined
  filters.type = ''
  sortField.value = ''
  sortOrder.value = 'desc'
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

function onSortChange({ prop, order }: { prop: string; order: 'ascending' | 'descending' | null }) {
  if (!order) {
    sortField.value = ''
    sortOrder.value = 'desc'
  } else {
    sortField.value = prop
    sortOrder.value = order === 'ascending' ? 'asc' : 'desc'
  }
  page.value = 1
  void load()
}

function csvCell(value: string | number): string {
  const text = String(value ?? '')
  return /[",\r\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text
}

async function exportCsv() {
  exporting.value = true
  try {
    const all: ReportRow[] = []
    const size = 100
    let current = 1
    for (;;) {
      const result = await getReportDetail({ ...currentParams(), page: current, pageSize: size })
      all.push(...result.items)
      if (result.items.length === 0 || all.length >= result.total || current >= 200) break
      current += 1
    }
    if (all.length === 0) {
      ElMessage.warning('当前筛选条件没有可导出的数据')
      return
    }
    const header = ['类型', '单号', '日期', '客户', '品名', '柜号', '箱数', '体积(m³)', '重量(吨)', '金额', '状态']
    const lines = [header.map(csvCell).join(',')]
    for (const row of all) {
      lines.push(
        [
          row.type === 'in' ? '入库' : '出库',
          row.no,
          row.date,
          row.customerName,
          row.productName,
          row.containerNo,
          row.boxes,
          measure(row.volumeCbm),
          measure(row.weightTon),
          money(row.amount),
          row.status === 'void' ? '已作废' : '已确认'
        ]
          .map(csvCell)
          .join(',')
      )
    }
    const blob = new Blob([`\ufeff${lines.join('\r\n')}`], { type: 'text/csv;charset=utf-8;' })
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = `明细报表_${todayText()}.csv`
    document.body.appendChild(link)
    link.click()
    document.body.removeChild(link)
    URL.revokeObjectURL(url)
    ElMessage.success(`已导出 ${all.length} 条明细`)
  } catch (e) {
    ElMessage.error(errorMessage(e, '导出失败'))
  } finally {
    exporting.value = false
  }
}

function openSettlement() {
  settlementVisible.value = true
  settlement.value = null
  if (!settlementCustomerId.value && customers.value.length > 0) {
    settlementCustomerId.value = customers.value[0].id
  }
}

async function loadSettlement() {
  if (!settlementCustomerId.value) {
    ElMessage.warning('请先选择客户')
    return
  }
  settlementLoading.value = true
  try {
    settlement.value = await getSettlement(settlementCustomerId.value, settlementMonth.value)
    generatedAt.value = new Date().toLocaleString('zh-CN', { hour12: false })
  } catch (e) {
    settlement.value = null
    ElMessage.error(errorMessage(e, '结算单加载失败'))
  } finally {
    settlementLoading.value = false
  }
}

function printSettlement() {
  window.print()
}

onMounted(() => {
  void loadOptions()
  void load()
})
</script>
