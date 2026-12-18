<template>
  <div class="report-page">
    <div class="kpis">
      <div class="kpi">
        <div class="lb">明细笔数</div>
        <div class="val">{{ totals.count }}<small>笔</small></div>
        <div class="sub">在库 {{ totals.liveCount }} · 已出仓 {{ totals.outCount }}</div>
      </div>
      <div class="kpi">
        <div class="lb">在库箱数</div>
        <div class="val">{{ boxText(totals.stockBoxes) }}<small>箱</small></div>
        <div class="sub">在库体积 {{ volText(totals.stockCbm) }} 方</div>
      </div>
      <div class="kpi">
        <div class="lb">在库应收仓租</div>
        <div class="val">{{ yuan(totals.liveRent) }}</div>
        <div class="sub">含已出仓累计 {{ yuan(totals.rent) }}</div>
      </div>
      <div class="kpi">
        <div class="lb">超时（&gt;30 天）</div>
        <div class="val">{{ totals.overdueCount }}<small>笔</small></div>
        <div class="sub" :class="{ 'is-down': totals.overdueCount > 0 }">
          {{ totals.liveCount ? `占在库 ${overdueShare}%` : '暂无在库' }}
        </div>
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
        v-model="month"
        type="month"
        value-format="YYYY-MM"
        placeholder="账期"
        style="width: 130px"
        @change="load"
      />
      <el-select
        v-model="filters.customerId"
        placeholder="全部客户"
        clearable
        filterable
        style="width: 170px"
        @change="load"
      >
        <el-option v-for="item in customers" :key="item.id" :label="item.name" :value="item.id" />
      </el-select>
      <div class="seg">
        <button
          v-for="option in STATUS_OPTIONS"
          :key="option.value"
          type="button"
          :class="{ on: filters.status === option.value }"
          @click="onStatus(option.value)"
        >
          {{ option.label }}
        </button>
      </div>
      <span class="grow" />
      <span class="note">点击表头排序：升序 → 降序 → 取消 · 共 {{ totals.count }} 笔 · 截至 {{ report.asOf || '—' }}</span>
      <el-button :disabled="!rows.length" @click="exportCsv">导出 CSV</el-button>
      <el-button type="primary" @click="openSettlement">结算单预览</el-button>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>出入库明细报表</h2>
        <span class="hint">批次级 · 在库 = 进仓 − 已出（作废不计）</span>
        <span class="scroll-tip">窄屏左右滑动查看全部列 →</span>
      </div>
      <div class="card-b flush">
        <div v-loading="loading" class="table-scroll report-scroll">
          <table class="report-table">
            <colgroup>
              <col
                v-for="(width, index) in COL_WIDTHS"
                :key="index"
                :style="{ width: `${width}px` }"
              />
            </colgroup>
            <thead>
              <tr>
                <th rowspan="2">仓库</th>
                <th rowspan="2">批次</th>
                <th rowspan="2">客户</th>
                <th rowspan="2">客户别名</th>
                <th colspan="5" class="grp g-in">进 仓</th>
                <th colspan="4" class="grp g-out">出 仓</th>
                <th colspan="4" class="grp g-st">实 时 库 存</th>
              </tr>
              <tr>
                <th
                  class="sortable"
                  :class="sortClass('inboundAt')"
                  title="点击排序：升序 → 降序 → 取消"
                  @click="toggleSort('inboundAt')"
                >
                  进仓日期<span class="sort-arrow">{{ arrow('inboundAt') }}</span>
                </th>
                <th>品名</th>
                <th>柜号</th>
                <th
                  class="num sortable"
                  :class="sortClass('inBoxes')"
                  title="点击排序：升序 → 降序 → 取消"
                  @click="toggleSort('inBoxes')"
                >
                  箱数<span class="sort-arrow">{{ arrow('inBoxes') }}</span>
                </th>
                <th
                  class="num sortable"
                  :class="sortClass('inCbm')"
                  title="点击排序：升序 → 降序 → 取消"
                  @click="toggleSort('inCbm')"
                >
                  体积<span class="sort-arrow">{{ arrow('inCbm') }}</span>
                </th>
                <th
                  class="sortable"
                  :class="sortClass('lastOutAt')"
                  title="点击排序：升序 → 降序 → 取消"
                  @click="toggleSort('lastOutAt')"
                >
                  出仓日期<span class="sort-arrow">{{ arrow('lastOutAt') }}</span>
                </th>
                <th class="num">笔数</th>
                <th class="num">箱数</th>
                <th class="num">体积</th>
                <th
                  class="num sortable"
                  :class="sortClass('stockBoxes')"
                  title="点击排序：升序 → 降序 → 取消"
                  @click="toggleSort('stockBoxes')"
                >
                  箱数<span class="sort-arrow">{{ arrow('stockBoxes') }}</span>
                </th>
                <th
                  class="num sortable"
                  :class="sortClass('stockCbm')"
                  title="点击排序：升序 → 降序 → 取消"
                  @click="toggleSort('stockCbm')"
                >
                  体积<span class="sort-arrow">{{ arrow('stockCbm') }}</span>
                </th>
                <th
                  class="num sortable"
                  :class="sortClass('chargeDays')"
                  title="点击排序：升序 → 降序 → 取消"
                  @click="toggleSort('chargeDays')"
                >
                  超时天<span class="sort-arrow">{{ arrow('chargeDays') }}</span>
                </th>
                <th
                  class="num sortable"
                  :class="sortClass('rent')"
                  title="点击排序：升序 → 降序 → 取消"
                  @click="toggleSort('rent')"
                >
                  仓租<span class="sort-arrow">{{ arrow('rent') }}</span>
                </th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="row in rows"
                :key="row.batchId"
                :class="{ 'is-live': row.status === 'in' }"
              >
                <td><span class="wh-tag">{{ row.warehouseCode }}</span></td>
                <td class="mono">{{ row.batchNo }}</td>
                <td class="ellipsis" :title="row.customerName">
                  <el-tooltip :content="row.customerName" placement="top" :show-after="150">
                    <span class="name-clip">{{ row.customerName }}</span>
                  </el-tooltip>
                </td>
                <td class="alias ellipsis">
                  <el-tooltip
                    :content="row.customerAlias || '—'"
                    placement="top"
                    :show-after="150"
                  >
                    <span class="name-clip">{{ row.customerAlias || '—' }}</span>
                  </el-tooltip>
                </td>
                <td class="mono">{{ row.inboundAt }}</td>
                <td class="ellipsis" :title="row.productName">{{ row.productName }}</td>
                <td class="mono ellipsis" :title="row.containerNo || '—'">
                  {{ row.containerNo || '—' }}
                </td>
                <td class="num">{{ boxText(row.inBoxes) }}</td>
                <td class="num">{{ volText(row.inCbm) }}</td>
                <td class="mono" :class="{ muted: !row.lastOutAt }">
                  {{ row.lastOutAt || '—' }}
                </td>
                <td class="num" :class="{ muted: !row.outboundCount }">
                  <button
                    v-if="row.outboundCount"
                    type="button"
                    class="flow-btn"
                    :title="`查看 ${row.batchNo} 的出库流水`"
                    @click="openFlow(row)"
                  >
                    {{ row.outboundCount }} 笔
                  </button>
                  <template v-else>0</template>
                </td>
                <td class="num" :class="{ muted: !row.outboundCount }">
                  {{ boxText(row.outBoxes) }}
                </td>
                <td class="num" :class="{ muted: !row.outboundCount }">
                  {{ volText(row.outCbm) }}
                </td>
                <td class="num">{{ boxText(row.stockBoxes) }}</td>
                <td class="num">{{ volText(row.stockCbm) }}</td>
                <td class="num">
                  <span v-if="row.overdue" class="pill bad">{{ row.chargeDays }}</span>
                  <template v-else>{{ row.chargeDays }}</template>
                </td>
                <td class="num"><b class="amount">{{ yuan(row.rent) }}</b></td>
              </tr>
              <tr v-if="!rows.length && !loading">
                <td colspan="17">
                  <div class="empty"><b>没有匹配的记录</b>调整账期、客户或状态后再看</div>
                </td>
              </tr>
            </tbody>
            <tfoot v-if="rows.length">
              <tr class="total">
                <td colspan="4">合计 {{ totals.count }} 笔</td>
                <td></td>
                <td></td>
                <td></td>
                <td class="num">{{ boxText(totals.inBoxes) }}</td>
                <td class="num">{{ volText(totals.inCbm) }}</td>
                <td></td>
                <td></td>
                <td class="num">{{ boxText(totals.outBoxes) }}</td>
                <td class="num">{{ volText(totals.outCbm) }}</td>
                <td class="num">{{ boxText(totals.stockBoxes) }}</td>
                <td class="num">{{ volText(totals.stockCbm) }}</td>
                <td></td>
                <td class="num">{{ yuan(totals.rent) }}</td>
              </tr>
            </tfoot>
          </table>
        </div>
      </div>
    </div>

    <div class="report-sum-grid">
      <div class="card">
        <div class="card-h">
          <h2>按仓库汇总</h2>
          <span class="hint">当前筛选 · 在库</span>
        </div>
        <div class="card-b flush">
          <div class="table-scroll">
            <table class="report-sum-table">
              <thead>
                <tr>
                  <th>仓库</th>
                  <th class="num">在库笔数</th>
                  <th class="num">在库箱数</th>
                  <th class="num">在库体积</th>
                  <th>库容占用</th>
                  <th class="num">在库仓租</th>
                </tr>
              </thead>
              <tbody>
                <tr v-if="!totals.liveCount">
                  <td colspan="6"><div class="empty">当前筛选下无在库记录</div></td>
                </tr>
                <template v-else>
                  <tr v-for="item in report.warehouses" :key="item.warehouseId">
                    <td><span class="wh-tag">{{ item.warehouseCode }}</span></td>
                    <td class="num">{{ item.liveCount }}</td>
                    <td class="num">{{ boxText(item.liveBoxes) }}</td>
                    <td class="num">{{ volText(item.liveCbm) }} 方</td>
                    <td>
                      <div class="report-bar">
                        <i class="g" :style="{ width: `${barWidth(item.liveCbm, warehouseMaxCbm)}%` }" />
                      </div>
                      <span class="bar-note">
                        {{ capacityPercent(item) }}% / {{ Math.round(item.capacityCbm) }}
                      </span>
                    </td>
                    <td class="num"><b>{{ yuan(item.liveRent) }}</b></td>
                  </tr>
                </template>
              </tbody>
            </table>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="card-h">
          <h2>按客户汇总</h2>
          <span class="hint">当前筛选 · 在库</span>
        </div>
        <div class="card-b flush">
          <div class="table-scroll">
            <table class="report-sum-table">
              <thead>
                <tr>
                  <th>客户</th>
                  <th class="num">在库笔数</th>
                  <th class="num">在库体积</th>
                  <th>体积占比</th>
                  <th class="num">在库仓租</th>
                </tr>
              </thead>
              <tbody>
                <tr v-if="!totals.liveCount">
                  <td colspan="5"><div class="empty">当前筛选下无在库记录</div></td>
                </tr>
                <template v-else>
                  <tr v-for="item in report.customers" :key="item.customerId">
                    <td class="ellipsis">
                      <el-tooltip :content="item.customerName" placement="top" :show-after="150">
                        <span class="name-clip">{{ item.customerName }}</span>
                      </el-tooltip>
                    </td>
                    <td class="num">{{ item.liveCount }}</td>
                    <td class="num">{{ volText(item.liveCbm) }} 方</td>
                    <td>
                      <div class="report-bar">
                        <i :style="{ width: `${barWidth(item.liveCbm, customerMaxCbm)}%` }" />
                      </div>
                      <span class="bar-note">{{ sharePercent(item.liveCbm, totals.stockCbm) }}%</span>
                    </td>
                    <td class="num"><b>{{ yuan(item.liveRent) }}</b></td>
                  </tr>
                </template>
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>

    <p class="report-note">
      在库 = 进仓 − 已出（作废不计），部分转仓按转出扣减；在库天数 = 账期末
      {{ report.asOf || '—' }} − 进仓日期。超时天 = 在库天数 − 客户免租天数（即计费天数）：
      在库行截止到账期末，已出仓行截止到出库日期；超时 &gt; 30 天按超时天判定。
      仓租 = 超时天 × 在库体积 × 客户单价；已出仓行取出口时锁定的仓租，出库后不再变动。
    </p>

    <el-dialog
      v-model="flowVisible"
      :title="flowTitle"
      width="760px"
      top="8vh"
      class="flow-dialog"
    >
      <div v-if="flowRow" class="flow">
        <p class="flow-meta">
          {{ flowRow.customerName }} · {{ flowRow.productName }} · 进仓 {{ flowRow.inboundAt }} ·
          进仓 {{ boxText(flowRow.inBoxes) }} 箱 / {{ volText(flowRow.inCbm) }} 方 · 当前剩余
          {{ boxText(flowRow.stockBoxes) }} 箱 / {{ volText(flowRow.stockCbm) }} 方
        </p>
        <table class="report-sum-table flow-table">
          <thead>
            <tr>
              <th>出库单</th>
              <th>日期</th>
              <th class="num">箱数</th>
              <th class="num">方数</th>
              <th class="num">计费天数</th>
              <th class="num">锁定仓租</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="line in flowRow.outbounds" :key="line.outNo">
              <td class="mono">{{ line.outNo }}</td>
              <td class="mono">{{ line.outAt }}</td>
              <td class="num">{{ boxText(line.boxes) }}</td>
              <td class="num">{{ volText(line.volumeCbm) }}</td>
              <td class="num">{{ line.chargeDays }}</td>
              <td class="num">{{ yuan(line.rent) }}</td>
            </tr>
            <tr v-if="!flowRow.outbounds.length">
              <td colspan="6"><div class="empty">该批次暂无有效出库</div></td>
            </tr>
          </tbody>
        </table>
        <p class="flow-total">
          累计出库 <b>{{ flowTotals.count }}</b> 笔 · <b>{{ boxText(flowTotals.boxes) }}</b> 箱 /
          <b>{{ volText(flowTotals.cbm) }}</b> 方 · 锁定仓租 <b>{{ yuan(flowTotals.rent) }}</b>
        </p>
      </div>
    </el-dialog>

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
  getInventoryReport,
  getSettlement,
  listCustomers,
  type Customer,
  type InventoryReport,
  type InventoryReportRow,
  type InventoryWarehouseSummary,
  type Settlement
} from '../api/business'
import { measure, money, monthText, todayText, errorMessage } from '../utils/format'

const COL_WIDTHS = [56, 100, 84, 58, 80, 76, 76, 54, 62, 80, 52, 54, 62, 54, 62, 60, 76]

const STATUS_OPTIONS = [
  { value: 'all', label: '全部' },
  { value: 'in', label: '仅在库' },
  { value: 'out', label: '已出仓' },
  { value: 'late', label: '超时 > 30 天' }
] as const

function emptyReport(): InventoryReport {
  return {
    month: monthText(),
    asOf: '',
    status: 'all',
    items: [],
    totals: {
      count: 0,
      liveCount: 0,
      outCount: 0,
      overdueCount: 0,
      inBoxes: 0,
      inCbm: 0,
      outBoxes: 0,
      outCbm: 0,
      stockBoxes: 0,
      stockCbm: 0,
      rent: 0,
      liveRent: 0
    },
    warehouses: [],
    customers: []
  }
}

const report = ref<InventoryReport>(emptyReport())
const loading = ref(false)
const error = ref('')
const month = ref(monthText())
const filters = reactive<{ customerId: number | undefined; status: string }>({
  customerId: undefined,
  status: 'all'
})

const customers = ref<Customer[]>([])

/** 可排序列与原型一致：升序 → 降序 → 取消；默认按进仓日期倒序。 */
const sortKey = ref('inboundAt')
const sortDir = ref<1 | -1>(-1)

const rows = computed(() => {
  const items = report.value.items
  const key = sortKey.value
  if (!key) return items
  const dir = sortDir.value
  return [...items].sort((a, b) => {
    const av = sortValue(a, key)
    const bv = sortValue(b, key)
    if (av < bv) return -dir
    if (av > bv) return dir
    return 0
  })
})

function sortValue(row: InventoryReportRow, key: string): string | number {
  switch (key) {
    case 'inBoxes':
      return row.inBoxes
    case 'inCbm':
      return row.inCbm
    case 'lastOutAt':
      return row.lastOutAt || ''
    case 'stockBoxes':
      return row.status === 'in' ? row.stockBoxes : 0
    case 'stockCbm':
      return row.status === 'in' ? row.stockCbm : 0
    case 'chargeDays':
      return row.chargeDays
    case 'rent':
      return row.rent
    default:
      return row.inboundAt
  }
}

function toggleSort(key: string) {
  if (sortKey.value !== key) {
    sortKey.value = key
    sortDir.value = 1
    return
  }
  if (sortDir.value === 1) {
    sortDir.value = -1
    return
  }
  sortKey.value = ''
  sortDir.value = 1
}

function sortClass(key: string): Record<string, boolean> {
  const on = sortKey.value === key
  return { 'is-sorted': on, 'is-desc': on && sortDir.value === -1 }
}

function arrow(key: string): string {
  if (sortKey.value !== key) return '⇅'
  return sortDir.value === 1 ? '▲' : '▼'
}

const flowVisible = ref(false)
const flowRow = ref<InventoryReportRow | null>(null)
const flowTitle = computed(() =>
  flowRow.value ? `批次 ${flowRow.value.batchNo} · 出库流水` : '出库流水'
)
const flowTotals = computed(() => {
  const list = flowRow.value?.outbounds ?? []
  return {
    count: list.length,
    boxes: list.reduce((sum, line) => sum + line.boxes, 0),
    cbm: list.reduce((sum, line) => sum + line.volumeCbm, 0),
    rent: list.reduce((sum, line) => sum + line.rent, 0)
  }
})

function openFlow(row: InventoryReportRow) {
  if (!row.outboundCount) return
  flowRow.value = row
  flowVisible.value = true
}

const totals = computed(() => report.value.totals)
const overdueShare = computed(() =>
  totals.value.liveCount
    ? Math.round((totals.value.overdueCount / totals.value.liveCount) * 100)
    : 0
)
const warehouseMaxCbm = computed(() =>
  Math.max(1, ...report.value.warehouses.map((item) => item.liveCbm))
)
const customerMaxCbm = computed(() =>
  Math.max(1, ...report.value.customers.map((item) => item.liveCbm))
)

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

function boxText(value: number | null | undefined): string {
  return Number(value ?? 0).toLocaleString('zh-CN')
}

/** 金额统一 ¥ + 千分位 + 两位小数（仅展示层）。 */
function yuan(value: number | null | undefined): string {
  const n = Number(value ?? 0)
  const safe = Number.isFinite(n) ? n : 0
  return `¥${safe.toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`
}

function volText(value: number | null | undefined): string {
  return Number(value ?? 0).toFixed(1)
}

function barWidth(value: number, max: number): number {
  if (!max || max <= 0) return 0
  return Math.min(100, Math.round((value / max) * 100))
}

function capacityPercent(item: InventoryWarehouseSummary): number {
  if (!item.capacityCbm || item.capacityCbm <= 0) return 0
  return Math.round((item.liveCbm / item.capacityCbm) * 100)
}

function sharePercent(value: number, total: number): number {
  if (!total || total <= 0) return 0
  return Math.round((value / total) * 100)
}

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

async function load() {
  loading.value = true
  error.value = ''
  try {
    report.value = await getInventoryReport({
      month: month.value,
      customerId: filters.customerId,
      status: filters.status
    })
  } catch (e) {
    report.value = emptyReport()
    error.value = errorMessage(e, '报表加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
  }
}

async function loadOptions() {
  try {
    const customerPage = await listCustomers({ page: 1, pageSize: 100 })
    customers.value = customerPage.items
    settlementCustomerId.value = customers.value[0]?.id
  } catch (e) {
    ElMessage.error(errorMessage(e, '客户下拉加载失败'))
  }
}

function onStatus(value: string) {
  if (filters.status === value) return
  filters.status = value
  void load()
}

function csvCell(value: string | number): string {
  const text = String(value ?? '')
  return /[",\r\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text
}

function exportCsv() {
  if (!rows.value.length) {
    ElMessage.warning('当前筛选条件没有可导出的数据')
    return
  }
  const header = [
    '仓库',
    '批次',
    '客户',
    '客户别名',
    '进仓日期',
    '品名',
    '柜号',
    '进仓箱数',
    '进仓体积',
    '出仓日期',
    '出库笔数',
    '出仓箱数',
    '出仓体积',
    '库存箱数',
    '库存体积',
    '超时天',
    '仓租'
  ]
  const lines = [header.map(csvCell).join(',')]
  for (const row of rows.value) {
    lines.push(
      [
        row.warehouseCode,
        row.batchNo,
        row.customerName,
        row.customerAlias,
        row.inboundAt,
        row.productName,
        row.containerNo,
        row.inBoxes,
        volText(row.inCbm),
        row.lastOutAt || '',
        row.outboundCount,
        row.outBoxes,
        volText(row.outCbm),
        row.stockBoxes,
        volText(row.stockCbm),
        row.chargeDays,
        money(row.rent)
      ]
        .map(csvCell)
        .join(',')
    )
  }
  const blob = new Blob([`\ufeff${lines.join('\r\n')}`], { type: 'text/csv;charset=utf-8;' })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = `出入库明细报表_${todayText()}.csv`
  document.body.appendChild(link)
  link.click()
  document.body.removeChild(link)
  URL.revokeObjectURL(url)
  ElMessage.success(`已导出 ${rows.value.length} 条批次明细`)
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

<style scoped>
.report-page {
  width: 100%;
}

/* 指标卡：≥1200 一行四张；1024 等窄屏收成 2×2，避免 3+1 折行。 */
.report-page .kpis {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
}

@media (max-width: 1200px) {
  .report-page .kpis {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

.kpi .sub.is-down {
  color: var(--danger);
}

.report-scroll {
  overflow-x: auto;
}

.report-table {
  width: 100%;
  min-width: 1146px;
  border-collapse: separate;
  border-spacing: 0;
  table-layout: fixed;
  font-size: 12px;
}

.report-table th,
.report-table td {
  padding: 7px 8px;
  border-bottom: 1px solid var(--line-soft);
  white-space: nowrap;
  text-align: left;
}

.report-table thead th {
  background: #f7f9fc;
  color: var(--ink-2);
  font-size: 11.5px;
  font-weight: 600;
  border-bottom: 1px solid var(--line);
}

.report-table thead tr:first-child th.grp {
  text-align: center;
  letter-spacing: 0.12em;
}

.report-table thead th.g-in {
  background: #e9f6ef;
  color: #137a4b;
}

.report-table thead th.g-out {
  background: #eaf1fc;
  color: #1d5fbf;
}

.report-table thead th.g-st {
  background: #fdf4e2;
  color: #a56800;
}

/* 仓库徽标：绿色编号胶囊 */
.report-page .wh-tag {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 36px;
  padding: 1px 8px;
  border-radius: 999px;
  border: 1px solid rgba(19, 122, 75, 0.2);
  background: #e9f6ef;
  color: #137a4b;
  font-family: var(--mono);
  font-size: 11px;
  font-weight: 700;
  line-height: 1.6;
}

.report-table .num {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.report-table tbody tr:hover td {
  background: #fbfcfe;
}

.report-table tbody tr.is-live td {
  background: rgba(15, 122, 90, 0.035);
}

.report-table tbody tr.is-live:hover td {
  background: rgba(15, 122, 90, 0.065);
}

.report-table tfoot td {
  background: #f7f9fc;
  border-top: 1px solid var(--line);
  border-bottom: none;
  font-weight: 650;
}

.report-table .ellipsis {
  overflow: hidden;
  text-overflow: ellipsis;
}

.report-table .alias {
  color: var(--ink-3);
}

/* 长客户名截断 + tooltip */
.name-clip {
  display: block;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.report-table .name-clip {
  max-width: 100%;
}

.report-sum-table .name-clip {
  max-width: 180px;
}

.report-table tbody td.muted {
  color: var(--ink-3);
}

.report-table thead th.sortable {
  cursor: pointer;
  user-select: none;
}

.report-table thead th.sortable:hover {
  color: var(--brand);
}

.report-table thead th.is-sorted {
  color: var(--brand);
}

.sort-arrow {
  display: inline-block;
  margin-left: 2px;
  font-size: 10px;
  opacity: 0.45;
}

.report-table thead th.is-sorted .sort-arrow {
  opacity: 1;
}

.flow-btn {
  padding: 1px 7px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: #fff;
  color: var(--brand);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
  cursor: pointer;
}

.flow-btn:hover {
  border-color: var(--brand);
  background: rgba(31, 95, 208, 0.06);
}

.flow-meta {
  margin: 0 0 10px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--ink-2);
}

.flow-table {
  width: 100%;
}

.flow-total {
  margin: 10px 0 0;
  font-size: 12px;
  color: var(--ink-2);
}

.flow-total b {
  font-variant-numeric: tabular-nums;
}

.report-sum-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
  margin-top: 12px;
}

.report-sum-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 12px;
}

.report-sum-table th,
.report-sum-table td {
  padding: 8px 12px;
  border-bottom: 1px solid var(--line-soft);
  text-align: left;
  white-space: nowrap;
}

.report-sum-table thead th {
  background: #f7f9fc;
  color: var(--ink-2);
  font-size: 11.5px;
  font-weight: 600;
}

.report-sum-table .num {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.report-sum-table .ellipsis {
  max-width: 180px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.report-sum-table tbody tr:last-child td {
  border-bottom: none;
}

.report-bar {
  display: inline-block;
  width: 72px;
  height: 6px;
  border-radius: 3px;
  background: #edf1f7;
  overflow: hidden;
  vertical-align: middle;
}

.report-bar i {
  display: block;
  height: 100%;
  border-radius: 3px;
  background: var(--brand);
}

.report-bar i.g {
  background: var(--green);
}

.bar-note {
  margin-left: 6px;
  font-size: 10.5px;
  color: var(--ink-3);
}

.report-note {
  margin: 10px 2px 0;
  font-size: 11.5px;
  line-height: 1.7;
  color: var(--ink-3);
}

@media (max-width: 1100px) {
  .report-sum-grid {
    grid-template-columns: 1fr;
  }
}
</style>
