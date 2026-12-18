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
    </div>

    <div class="card">
      <div class="card-h card-h-actions">
        <h2>出入库明细</h2>
        <span class="hint">点击表头排序：升序 → 降序 → 取消</span>
        <span class="scroll-tip">左右滑动查看全部列 →</span>
        <span class="grow" />
        <el-button type="primary" @click="openSettlement">结算单预览</el-button>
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
              <div class="empty"><b>没有匹配的记录</b>调整筛选条件后再看</div>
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

    <el-dialog v-model="settlementVisible" title="结算单预览" width="960px" top="4vh" class="settle-dialog">
      <div class="settle-filters no-print">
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

      <div v-if="!settlement && !settlementLoading" class="settle-empty">
        <div class="mark"><i></i></div>
        <b>选择客户与月份，生成结算单</b>
        <span>按当月出库锁定仓租汇总，杂费单列</span>
      </div>

      <div v-else v-loading="settlementLoading" class="settle-doc">
        <template v-if="settlement">
          <div class="settle-hero">
            <div class="settle-brand">
              <span class="settle-logo">华</span>
              <div class="settle-brand-text"><b>华荣仓储</b><i>HUARONG · 月度结算</i></div>
              <span class="settle-flag">月度结算单</span>
            </div>
            <div class="settle-head">
              <div class="settle-id">
                <span class="kicker">客户 / CUSTOMER</span>
                <h2>{{ settlement.customerName }}</h2>
                <p>结算月份 {{ settlement.month }} · 生成于 {{ generatedAt }}</p>
              </div>
              <div class="settle-amount">
                <span>应收合计</span>
                <b>{{ money(settlement.total) }}</b><small>元</small>
              </div>
            </div>
            <div class="settle-metas">
              <div><span>结算月份</span><b>{{ settlement.month }}</b></div>
              <div><span>出库单</span><b>{{ settleOutCount }} 笔</b></div>
              <div><span>计费体积</span><b>{{ measure(settleVolume) }} m³</b></div>
              <div><span>计费天数</span><b>{{ settleChargeDays }} 天</b></div>
            </div>
          </div>

          <div class="settle-metrics">
            <div class="settle-metric">
              <div class="lb"><i></i>出库仓租</div>
              <div class="v">{{ money(settlement.rentTotal) }}<small>元</small></div>
              <div class="sub">按出库单锁定仓租</div>
            </div>
            <div class="settle-metric">
              <div class="lb"><i class="o"></i>应收杂费</div>
              <div class="v">{{ money(settlement.feeTotal) }}<small>元</small></div>
              <div class="sub">当月应收杂费合计</div>
            </div>
            <div class="settle-metric">
              <div class="lb"><i class="b"></i>应付杂费</div>
              <div class="v">{{ money(settlement.payableTotal) }}<small>元</small></div>
              <div class="sub">供应商成本，不计入应收</div>
            </div>
          </div>

          <div class="settle-body">
            <section class="settle-sec">
              <h3>出库仓租明细 <span>{{ settleOutCount }} 笔</span></h3>
              <table class="settle-table">
                <thead>
                  <tr>
                    <th>出库单号</th><th>出库日期</th><th>批次号</th><th>品名</th>
                    <th class="num">箱数</th><th class="num">体积</th><th class="num">天数 / 计费</th><th class="num">仓租</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="row in settlement.outbounds" :key="row.outNo">
                    <td class="mono">{{ row.outNo }}</td>
                    <td class="mono">{{ row.outAt }}</td>
                    <td class="mono">{{ row.batchNo }}</td>
                    <td>{{ row.productName }}</td>
                    <td class="num">{{ row.boxes }}</td>
                    <td class="num">{{ measure(row.volumeCbm) }}</td>
                    <td class="num">{{ row.days }} / {{ row.chargeDays }}</td>
                    <td class="num"><b>{{ money(row.rent) }}</b></td>
                  </tr>
                  <tr v-if="!settlement.outbounds.length">
                    <td colspan="8" class="settle-none">该月没有出库记录</td>
                  </tr>
                </tbody>
              </table>
            </section>

            <section class="settle-sec">
              <h3>杂费明细 <span>{{ settlement.fees.length }} 笔</span></h3>
              <table class="settle-table">
                <thead>
                  <tr>
                    <th>单号</th><th>日期</th><th>类别</th><th>方向</th><th>供应商</th><th>项目</th>
                    <th class="num">金额</th><th class="num">已核销</th><th>收费状态</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="row in settlement.fees" :key="row.feeNo">
                    <td class="mono">{{ row.feeNo }}</td>
                    <td class="mono">{{ row.feeDate }}</td>
                    <td>{{ row.category === 'in' ? '入库' : row.category === 'out' ? '出库' : '其他' }}</td>
                    <td>{{ row.direction === 'payable' ? '应付' : '应收' }}</td>
                    <td>{{ row.supplier || '—' }}</td>
                    <td>{{ row.item }}</td>
                    <td class="num"><b>{{ money(row.amount) }}</b></td>
                    <td class="num">{{ money(row.paidAmount) }}</td>
                    <td>
                      <span class="pill" :class="row.paid === 1 ? 'ok' : 'wait'">
                        {{ row.paid === 1 ? '已结清' : '未结清' }}
                      </span>
                    </td>
                  </tr>
                  <tr v-if="!settlement.fees.length">
                    <td colspan="9" class="settle-none">该月没有杂费记录</td>
                  </tr>
                </tbody>
              </table>
            </section>

            <div class="settle-summary">
              <div class="srow"><span>仓租合计</span><b>{{ money(settlement.rentTotal) }}</b></div>
              <div class="srow"><span>应收杂费</span><b>{{ money(settlement.feeTotal) }}</b></div>
              <div class="srow is-mute"><span>应付杂费（成本参考，不计入应收）</span><b>{{ money(settlement.payableTotal) }}</b></div>
              <div class="srow is-total"><span>应收合计</span><b>{{ money(settlement.total) }} 元</b></div>
              <div class="scn">人民币（大写）：{{ rmbUpper(settlement.total) }}</div>
            </div>

            <div class="settle-formula">
              <span>计费口径</span>
              本单汇总 {{ settlement.month }} 月 {{ settleOutCount }} 笔出库锁定仓租与 {{ settlement.fees.length }} 笔杂费；
              应收合计 = 仓租合计 + 应收杂费，应付杂费仅作成本参考。
            </div>

            <div class="settle-foot">
              <span>提示：可直接截图发送给客户，金额与明细以本单为准。</span>
              <span>生成时间 {{ generatedAt }}</span>
            </div>
          </div>
        </template>
      </div>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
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

const settleOutCount = computed(() => settlement.value?.outbounds.length ?? 0)
const settleVolume = computed(
  () => settlement.value?.outbounds.reduce((sum, row) => sum + row.volumeCbm, 0) ?? 0
)
const settleChargeDays = computed(
  () => settlement.value?.outbounds.reduce((sum, row) => sum + row.chargeDays, 0) ?? 0
)

function rmbUpper(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return '零元整'
  const digits = '零壹贰叁肆伍陆柒捌玖'
  const units = ['', '拾', '佰', '仟']
  const groups = ['', '万', '亿', '兆']
  let cents = Math.round(value * 100)
  const fen = cents % 10
  cents = Math.floor(cents / 10)
  const jiao = cents % 10
  let integer = Math.floor(cents / 10)
  let result = ''
  let group = 0
  while (integer > 0) {
    const part = integer % 10000
    let text = ''
    let rest = part
    let zero = false
    for (let i = 0; i < 4 && rest > 0; i++) {
      const digit = rest % 10
      if (digit === 0) {
        if (text && !zero) {
          text = '零' + text
          zero = true
        }
      } else {
        text = digits[digit] + units[i] + text
        zero = false
      }
      rest = Math.floor(rest / 10)
    }
    if (text) result = text + groups[group] + result
    integer = Math.floor(integer / 10000)
    group += 1
  }
  result = result.replace(/零+/g, '零').replace(/零$/, '') || '零'
  let text = result + '元'
  if (jiao === 0 && fen === 0) {
    text += '整'
  } else {
    if (jiao > 0) text += digits[jiao] + '角'
    if (fen > 0) text += (jiao === 0 ? '零' : '') + digits[fen] + '分'
  }
  return text
}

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
