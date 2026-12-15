<template>
  <div>
    <div class="kpis">
      <div class="kpi">
        <div class="lb">明细笔数</div>
        <div class="val">{{ total }}<small>笔</small></div>
        <div class="sub">{{ dateRange[0] }} 至 {{ dateRange[1] }}</div>
      </div>
      <div class="kpi">
        <div class="lb">总箱数</div>
        <div class="val">{{ rows.reduce((sum, row) => sum + row.boxes, 0) }}<small>箱</small></div>
        <div class="sub">当前页明细合计</div>
      </div>
      <div class="kpi">
        <div class="lb">总体积</div>
        <div class="val">{{ measure(rows.reduce((sum, row) => sum + row.volumeCbm, 0)) }}<small>m³</small></div>
        <div class="sub">当前页明细合计</div>
      </div>
      <div class="kpi">
        <div class="lb">总金额</div>
        <div class="val">{{ money(rows.reduce((sum, row) => sum + row.amount, 0)) }}<small>元</small></div>
        <div class="sub">当前页明细合计</div>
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

    <div class="toolbar">
      <el-date-picker
        v-model="dateRange"
        type="daterange"
        value-format="YYYY-MM-DD"
        start-placeholder="开始日期"
        end-placeholder="结束日期"
        style="width: 250px"
      />
      <el-select v-model="filters.customerId" placeholder="全部客户" clearable filterable style="width: 160px">
        <el-option v-for="item in customers" :key="item.id" :label="item.name" :value="item.id" />
      </el-select>
      <el-select v-model="filters.productId" placeholder="全部品名" clearable filterable style="width: 150px">
        <el-option v-for="item in products" :key="item.id" :label="item.name" :value="item.id" />
      </el-select>
      <el-select v-model="filters.type" placeholder="全部类型" clearable style="width: 120px">
        <el-option label="全部类型" value="all" />
        <el-option label="入库" value="in" />
        <el-option label="出库" value="out" />
      </el-select>
      <div class="search">
        <el-input
          v-model="filters.keyword"
          placeholder="单号 / 柜号 / 客户 / 品名"
          clearable
          @keyup.enter="onSearch"
          @clear="onSearch"
        />
      </div>
      <el-button type="primary" plain @click="onSearch">查询</el-button>
      <el-button @click="onReset">重置</el-button>
      <span class="grow" />
      <span class="note">共 {{ total }} 条</span>
      <el-button :loading="exporting" @click="exportCsv">导出 CSV</el-button>
      <el-button type="primary" @click="openSettlement">结算单预览</el-button>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>出入库明细</h2>
        <span class="hint">点击表头排序：升序 → 降序 → 取消</span>
      </div>
      <div class="card-b flush">
        <div class="table-scroll">
          <el-table
            v-loading="loading"
            :data="rows"
            size="small"
            scrollbar-always-on
            @sort-change="onSortChange"
          >
            <el-table-column label="类型" width="68">
              <template #default="{ row }">
                <span class="pill" :class="row.type === 'in' ? 'info' : 'ok'">
                  {{ row.type === 'in' ? '入库' : '出库' }}
                </span>
              </template>
            </el-table-column>
            <el-table-column prop="no" label="单号" width="150" sortable="custom" class-name="mono nowrap" />
            <el-table-column prop="date" label="日期" width="100" sortable="custom" class-name="mono nowrap" />
            <el-table-column prop="customerName" label="客户" min-width="100" sortable="custom" show-overflow-tooltip />
            <el-table-column prop="productName" label="品名" min-width="92" sortable="custom" show-overflow-tooltip />
            <el-table-column prop="containerNo" label="柜号" min-width="100" show-overflow-tooltip />
            <el-table-column prop="boxes" label="箱数" width="70" align="right" sortable="custom" class-name="num" />
            <el-table-column prop="volumeCbm" label="体积" width="80" align="right" sortable="custom" class-name="num">
              <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
            </el-table-column>
            <el-table-column label="重量" width="80" align="right" class-name="num">
              <template #default="{ row }">{{ measure(row.weightTon) }}</template>
            </el-table-column>
            <el-table-column prop="amount" label="金额" width="92" align="right" sortable="custom" class-name="num">
              <template #default="{ row }"><span class="amount">{{ money(row.amount) }}</span></template>
            </el-table-column>
            <el-table-column label="状态" width="76">
              <template #default="{ row }">
                <span class="pill" :class="row.status === 'void' ? 'mute' : 'ok'">
                  {{ row.status === 'void' ? '已作废' : '已确认' }}
                </span>
              </template>
            </el-table-column>
            <template #empty>
              <div class="empty"><b>暂无数据</b>调整筛选后再看</div>
            </template>
          </el-table>
        </div>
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
              <el-table-column label="方向" width="72">
                <template #default="{ row }">{{ row.direction === 'payable' ? '应付' : '应收' }}</template>
              </el-table-column>
              <el-table-column prop="supplier" label="供应商" min-width="110" show-overflow-tooltip />
              <el-table-column prop="item" label="项目" min-width="140" />
              <el-table-column label="金额" width="105" align="right">
                <template #default="{ row }">{{ money(row.amount) }}</template>
              </el-table-column>
              <el-table-column label="已核销" width="105" align="right">
                <template #default="{ row }">{{ money(row.paidAmount) }}</template>
              </el-table-column>
              <el-table-column label="收费状态" width="95">
                <template #default="{ row }">{{ row.paid === 1 ? '已结清' : '未结清' }}</template>
              </el-table-column>
              <template #empty>
                <el-empty description="该月没有杂费记录" />
              </template>
            </el-table>
          </div>

          <div class="settlement-total">
            <span>仓租合计：{{ money(settlement.rentTotal) }} 元</span>
            <span>应收杂费：{{ money(settlement.feeTotal) }} 元</span>
            <span>应付杂费：{{ money(settlement.payableTotal) }} 元</span>
            <span>应收总计：<strong>{{ money(settlement.total) }} 元</strong></span>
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
  keyword: string
}>({
  customerId: undefined,
  productId: undefined,
  type: '',
  keyword: ''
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
    keyword: filters.keyword.trim(),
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
  filters.keyword = ''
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
