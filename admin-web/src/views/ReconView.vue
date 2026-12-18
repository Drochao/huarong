<template>
  <div>
    <div class="toolbar">
      <el-button type="primary" plain :loading="reconLoading || lineLoading" @click="reloadAll">
        刷新
      </el-button>
      <span class="grow" />
      <span class="note">共 {{ reconRows.length }} 位客户 · 按月结算</span>
    </div>

    <el-alert
      v-if="reconError"
      :title="reconError"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" plain class="retry-button" @click="loadRecon">重试</el-button>
    </el-alert>

    <div class="kpis">
      <div class="kpi">
        <div class="lb">出库批次</div>
        <div class="val">{{ batchTotals.batchCount }}<small>批</small></div>
        <div class="sub">{{ month }} · 本月有出库的批次</div>
      </div>
      <div class="kpi">
        <div class="lb">出库单</div>
        <div class="val">{{ batchTotals.outboundCount }}<small>笔</small></div>
        <div class="sub">
          {{ batchTotals.voidCount ? `另有 ${batchTotals.voidCount} 笔作废，不计合计` : '不含作废单' }}
        </div>
      </div>
      <div class="kpi">
        <div class="lb">结算金额</div>
        <div class="val">{{ money(batchTotals.settleAmount) }}<small>元</small></div>
        <div class="sub">
          含杂费后应收 {{ money(round2(batchTotals.settleAmount + batchTotals.feeTotal)) }}
        </div>
      </div>
      <div class="kpi">
        <div class="lb">未收租金</div>
        <div class="val">{{ money(batchTotals.unreceived) }}<small>元</small></div>
        <div class="sub">
          杂费未收 {{ money(batchTotals.feeUnpaid) }} · 在库预估
          {{ money(batchTotals.pendingRent) }}
        </div>
      </div>
      <div class="kpi">
        <div class="lb">系统仓租</div>
        <div class="val">{{ money(batchTotals.systemRent) }}<small>元</small></div>
        <div class="sub">按每笔出库锁定</div>
      </div>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>按客户汇总</h2>
        <span class="hint">{{ month }} · 仓租于出库时锁定，占比按结算金额</span>
      </div>
      <div class="card-b flush">
        <div class="table-scroll">
          <el-table v-loading="reconLoading" :data="reconRows" class="recon-table" scrollbar-always-on>
            <el-table-column prop="customerName" label="客户" min-width="116" show-overflow-tooltip>
              <template #default="{ row }"><b>{{ row.customerName }}</b></template>
            </el-table-column>
            <el-table-column prop="outboundRent" label="系统仓租" min-width="88" align="right">
              <template #default="{ row }">{{ money(row.outboundRent) }}</template>
            </el-table-column>
            <el-table-column prop="feeTotal" label="杂费合计" min-width="88" align="right">
              <template #default="{ row }">{{ money(row.feeTotal) }}</template>
            </el-table-column>
            <el-table-column prop="feeUnpaid" label="应收未收" min-width="88" align="right">
              <template #default="{ row }">
                <b v-if="row.feeUnpaid > 0" class="unpaid-text">{{ money(row.feeUnpaid) }}</b>
                <span v-else class="muted">已收清</span>
              </template>
            </el-table-column>
            <el-table-column prop="feePayableUnpaid" label="应付未付" min-width="88" align="right">
              <template #default="{ row }">
                <b v-if="row.feePayableUnpaid > 0" class="unpaid-text">{{ money(row.feePayableUnpaid) }}</b>
                <span v-else class="muted">已付清</span>
              </template>
            </el-table-column>
            <el-table-column prop="pendingRent" label="在库预估" min-width="88" align="right">
              <template #default="{ row }">{{ money(row.pendingRent) }}</template>
            </el-table-column>
            <el-table-column prop="total" label="结算金额" min-width="92" align="right">
              <template #default="{ row }"><span class="amount">{{ money(row.total) }}</span></template>
            </el-table-column>
            <el-table-column label="占比" min-width="94">
              <template #default="{ row }">
                <div class="bar-cell">
                  <div class="bar-track">
                    <div
                      class="bar-fill"
                      :style="{ width: (reconTotals.max ? Math.round(row.total / reconTotals.max * 100) : 0) + '%' }"
                    />
                  </div>
                  <span>{{ reconTotals.total ? Math.round(row.total / reconTotals.total * 100) : 0 }}%</span>
                </div>
              </template>
            </el-table-column>
            <template #empty>
              <div class="empty"><b>该月没有对账数据</b>换个月份再看看</div>
            </template>
          </el-table>
        </div>
      </div>
    </div>

    <el-alert
      v-if="lineError && viewMode === 'flat'"
      :title="lineError"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" plain class="retry-button" @click="loadLines">重试</el-button>
    </el-alert>

    <el-alert
      v-if="batchError && viewMode === 'batch'"
      :title="batchError"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" plain class="retry-button" @click="loadBatches">重试</el-button>
    </el-alert>

    <div ref="listCardRef" class="card">
      <div class="card-h">
        <h2>出库明细</h2>
        <span class="hint">{{ viewHint }}</span>
        <span class="scroll-tip">左右滑动查看全部列 →</span>
        <div class="legend">
          <span><i class="parent" />批次父行</span>
          <span><i class="child" />出库单子行</span>
          <span><i class="stock" />在库余量（不计入）</span>
        </div>
      </div>
      <div class="card-b">
        <div class="filters" style="margin-bottom: 0">
          <el-date-picker
            v-model="month"
            type="month"
            value-format="YYYY-MM"
            placeholder="选择月份"
            style="width: 150px"
            @change="onMonthChange"
          />
          <el-select
            v-model="lineCustomerId"
            placeholder="全部客户"
            clearable
            filterable
            style="width: 180px"
            @change="loadActive"
          >
            <el-option
              v-for="item in customers"
              :key="item.id"
              :label="item.name"
              :value="item.id"
            />
          </el-select>
          <el-radio-group v-model="viewMode" size="small" @change="onViewChange">
            <el-radio-button value="batch">按批次</el-radio-button>
            <el-radio-button value="flat">按出库单</el-radio-button>
          </el-radio-group>
          <template v-if="viewMode === 'batch'">
            <el-button plain size="small" @click="expandAllBatches">展开全部</el-button>
            <el-button plain size="small" @click="collapseAllBatches">收起全部</el-button>
          </template>
          <el-checkbox v-model="showVoid" size="small">显示作废单</el-checkbox>
          <span class="grow" />
          <span class="muted">
            <template v-if="viewMode === 'batch'">
              {{ batchTotals.batchCount }} 批次 · {{ batchTotals.outboundCount }} 笔 · 已收
              {{ money(batchTotals.receivedAmount) }} 元
            </template>
            <template v-else>
              {{ lineTotals.count }} 笔 · 已收 {{ money(lineTotals.receivedAmount) }} 元
            </template>
          </span>
          <el-button
            plain
            :loading="exporting"
            :disabled="viewMode === 'batch' ? batchRows.length === 0 : lineRows.length === 0"
            @click="exportCurrent"
          >
            导出对账单
          </el-button>
        </div>
      </div>
      <div v-if="viewMode === 'batch'" class="card-b flush">
        <div class="table-scroll">
          <el-table
            ref="batchTableRef"
            v-loading="batchLoading"
            :data="batchTableRows"
            class="recon-table"
            :row-key="batchRowKey"
            :tree-props="{ children: 'lines' }"
            :row-class-name="batchRowClass"
            size="small"
            scrollbar-always-on
            @expand-change="onBatchExpand"
          >
            <el-table-column label="批次 / 出库单" :width="colW(19)" fixed="left">
              <template #default="{ row }">
                <div v-if="row.lines" class="cell-main">
                  <div class="idline">
                    <b class="mono">{{ row.batchNo }}</b>
                    <span class="pill info">{{ row.outboundCount }} 单</span>
                    <span v-if="row.voidCount > 0" class="pill bad">含 {{ row.voidCount }} 作废</span>
                  </div>
                  <div class="muted subline">
                    {{ row.productName }} · 柜号 {{ row.containerNo || '无柜号' }}
                  </div>
                  <div v-if="row.remainingCbm > 0" class="subline stock-line">
                    在库余 {{ measure(row.remainingCbm) }} m³ · 预估 ¥{{ money(row.pendingRent) }}（不计入）
                  </div>
                  <div v-else class="muted subline">已全部出库 · 无在库预估</div>
                </div>
                <div v-else class="cell-main">
                  <div class="idline">
                    <b class="mono">{{ row.outNo }}</b>
                    <span v-if="row.status === 'void'" class="pill bad">作废</span>
                    <span v-else class="pill mute">第 {{ lineSeq(row.outboundId) }} 次</span>
                    <span
                      v-if="row.overrideAmount !== null && row.status !== 'void'"
                      class="pill wait"
                    >
                      一口价
                    </span>
                  </div>
                  <div class="muted subline">{{ row.batchNo }} · {{ row.productName }}</div>
                </div>
              </template>
            </el-table-column>
            <el-table-column label="客户" :width="colW(10)" show-overflow-tooltip>
              <template #default="{ row }">
                <b v-if="row.lines">{{ row.customerName }}</b>
                <span v-else class="muted">{{ row.customerName }}</span>
              </template>
            </el-table-column>
            <el-table-column label="仓库" :width="colW(7)" align="center">
              <template #default="{ row }">
                <span v-if="row.lines" class="pill info">{{ row.warehouseCode }}</span>
                <span v-else class="muted">{{ row.warehouseCode }}</span>
              </template>
            </el-table-column>
            <el-table-column label="计费 / 出库日期" :width="colW(9)">
              <template #default="{ row }">
                <template v-if="row.lines">
                  <b>{{ row.outboundCount }} 段计费</b>
                  <div class="muted nowrap">
                    {{ shortDay(row.firstOutAt) }} ~ {{ shortDay(row.lastOutAt) }}
                  </div>
                  <div class="muted">免租 {{ row.freeDays }} 天</div>
                </template>
                <template v-else>
                  <b class="mono">{{ shortDay(row.outAt) }}</b>
                  <div class="muted nowrap">{{ row.rateName || '—' }}</div>
                </template>
              </template>
            </el-table-column>
            <el-table-column label="体积 m³" :width="colW(5.5)" align="right">
              <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
            </el-table-column>
            <el-table-column label="系统仓租" :width="colW(7)" align="right">
              <template #default="{ row }">{{ money(row.systemRent) }}</template>
            </el-table-column>
            <el-table-column label="结算金额" :width="colW(7.5)" align="right">
              <template #default="{ row }">
                <span class="amount">{{ money(row.settleAmount) }}</span>
                <div v-if="row.lines && row.voidCount > 0" class="muted">不含作废</div>
                <div v-else-if="!row.lines && row.overrideAmount !== null" class="muted">
                  一口价
                </div>
              </template>
            </el-table-column>
            <el-table-column label="差额" :width="colW(6.5)" align="right">
              <template #default="{ row }">
                <span v-if="row.diff === 0" class="muted">—</span>
                <span v-else-if="row.diff > 0" class="diff-down">让利 {{ money(row.diff) }}</span>
                <span v-else class="diff-up">加收 {{ money(-row.diff) }}</span>
              </template>
            </el-table-column>
            <el-table-column label="杂费" :width="colW(7)" align="right">
              <template #default="{ row }">
                <template v-if="row.feeTotal > 0">
                  {{ money(row.feeTotal) }}
                  <div v-if="row.feeUnpaid > 0" class="muted warn-text">
                    未收 {{ money(row.feeUnpaid) }}
                  </div>
                  <div v-else class="muted">已结清</div>
                </template>
                <span v-else class="muted">—</span>
              </template>
            </el-table-column>
            <el-table-column label="收款" :width="colW(8.5)">
              <template #default="{ row }">
                <template v-if="row.lines">
                  <span
                    class="pill"
                    :class="row.unreceived <= 0 ? 'ok' : row.receivedAmount > 0 ? 'wait' : 'bad'"
                  >
                    {{ row.unreceived <= 0 ? '已收清' : row.receivedAmount > 0 ? '部分收' : '未收' }}
                  </span>
                  <div v-if="row.receivedAmount > 0" class="muted">
                    已收 {{ money(row.receivedAmount) }}
                  </div>
                  <div v-if="row.unreceived > 0" class="muted warn-text">
                    待收 {{ money(row.unreceived) }}
                  </div>
                </template>
                <template v-else>
                  <span
                    class="pill"
                    :class="row.settled ? 'ok' : row.receivedAmount > 0 ? 'wait' : 'bad'"
                  >
                    {{ row.settled ? '已收清' : row.receivedAmount > 0 ? '部分收' : '未收' }}
                  </span>
                  <div v-if="row.receivedAt" class="muted">{{ shortTime(row.receivedAt) }}</div>
                  <div v-else-if="!row.settled && row.receivedAmount > 0" class="muted">
                    已收 {{ money(row.receivedAmount) }}
                  </div>
                </template>
              </template>
            </el-table-column>
            <el-table-column label="操作" :width="fillW(BATCH_COL_PERCENTS)" fixed="right">
              <template #default="{ row }">
                <div v-if="row.lines" class="row-ops is-batch">
                  <el-button link type="primary" class="op-main" @click="openBatchBill(row)">批次账单</el-button>
                  <el-button link class="op-sub" @click="toggleBatch(row)">
                    {{ isBatchExpanded(row.batchId) ? '收起' : `展开 ${row.outboundCount} 单` }}
                  </el-button>
                </div>
                <div v-else class="row-ops">
                  <el-button link type="primary" class="op-main" @click="openBill(row)">出库单账单</el-button>
                  <el-dropdown
                    v-if="canWrite"
                    trigger="click"
                    placement="bottom-end"
                    @command="onLineCommand($event, row)"
                  >
                    <el-button link class="op-more-btn">更多<span class="caret">▾</span></el-button>
                    <template #dropdown>
                      <el-dropdown-menu>
                        <el-dropdown-item command="deal" :disabled="row.status === 'void'">
                          {{ row.overrideAmount !== null ? '改一口价' : '调整金额' }}
                        </el-dropdown-item>
                        <el-dropdown-item v-if="!row.settled" command="receipt" :disabled="row.status === 'void'">
                          标记已收
                        </el-dropdown-item>
                        <el-dropdown-item v-if="row.receivedAmount > 0" command="undo" :disabled="row.status === 'void'">
                          撤销收款
                        </el-dropdown-item>
                      </el-dropdown-menu>
                    </template>
                  </el-dropdown>
                </div>
              </template>
            </el-table-column>
            <template #empty>
              <div class="empty">
                <b>该月没有出库明细</b>换个月份或客户筛选再看看；批次有在库但本月未出库时不会出现
              </div>
            </template>
          </el-table>
        </div>
      </div>
      <div v-if="viewMode === 'flat'" class="card-b flush">
        <div class="table-scroll">
          <el-table v-loading="lineLoading" :data="flatRows" class="recon-table" size="small" scrollbar-always-on>
            <el-table-column label="出库单" :width="colW(12)" fixed="left">
              <template #default="{ row }">
                <div class="idline">
                  <span class="mono">{{ row.outNo }}</span>
                  <span v-if="row.status === 'void'" class="pill bad">作废</span>
                </div>
                <div class="muted subline">{{ lineSeq(row.outboundId) === 1 ? '首次出库' : `第 ${lineSeq(row.outboundId)} 次` }}</div>
              </template>
            </el-table-column>
            <el-table-column label="批次号" :width="colW(9.5)" show-overflow-tooltip>
              <template #default="{ row }">
                <span class="mono">{{ row.batchNo }}</span>
                <div class="muted subline">{{ row.productName }}</div>
              </template>
            </el-table-column>
            <el-table-column prop="customerName" label="客户" :width="colW(9)" show-overflow-tooltip />
            <el-table-column label="仓库" :width="colW(4.5)" align="center">
              <template #default="{ row }">
                <span class="pill info">{{ row.warehouseCode }}</span>
              </template>
            </el-table-column>
            <el-table-column prop="outAt" label="出库日期" :width="colW(7)" class-name="mono nowrap" />
            <el-table-column label="计费天数" :width="colW(7.5)">
              <template #default="{ row }">
                <b>{{ row.chargeDays }} 天</b>
                <div class="muted">在库 {{ row.days }} · 免租 {{ row.freeDays }}</div>
              </template>
            </el-table-column>
            <el-table-column label="体积" :width="colW(5)" align="right">
              <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
            </el-table-column>
            <el-table-column label="系统仓租" :width="colW(6.5)" align="right">
              <template #default="{ row }">{{ money(row.systemRent) }}</template>
            </el-table-column>
            <el-table-column label="结算金额" :width="colW(7)" align="right">
              <template #default="{ row }">
                <span class="amount">{{ money(row.settleAmount) }}</span>
                <div v-if="row.overrideAmount !== null" class="muted">一口价</div>
              </template>
            </el-table-column>
            <el-table-column label="差额" :width="colW(6)" align="right">
              <template #default="{ row }">
                <span v-if="row.diff === 0" class="muted">—</span>
                <span v-else-if="row.diff > 0" class="diff-down">让利 {{ money(row.diff) }}</span>
                <span v-else class="diff-up">加收 {{ money(-row.diff) }}</span>
              </template>
            </el-table-column>
            <el-table-column label="本单杂费" :width="colW(6.5)" align="right">
              <template #default="{ row }">
                <template v-if="row.feeTotal > 0">
                  {{ money(row.feeTotal) }}
                  <div v-if="row.feeUnpaid > 0" class="muted warn-text">
                    未收 {{ money(row.feeUnpaid) }}
                  </div>
                  <div v-else class="muted">已结清</div>
                </template>
                <span v-else class="muted">—</span>
              </template>
            </el-table-column>
            <el-table-column label="收款" :width="colW(7.5)">
              <template #default="{ row }">
                <span
                  class="pill"
                  :class="row.settled ? 'ok' : row.receivedAmount > 0 ? 'wait' : 'bad'"
                >
                  {{ row.settled ? '已收清' : row.receivedAmount > 0 ? '部分收' : '未收' }}
                </span>
                <div v-if="row.receivedAt" class="muted">{{ shortTime(row.receivedAt) }}</div>
                <div v-else-if="!row.settled && row.receivedAmount > 0" class="muted">
                  已收 {{ money(row.receivedAmount) }}
                </div>
              </template>
            </el-table-column>
            <el-table-column label="操作" :width="fillW(FLAT_COL_PERCENTS)" fixed="right">
              <template #default="{ row }">
                <div class="row-ops">
                  <el-button link type="primary" class="op-main" @click="openBill(row)">出库单账单</el-button>
                  <el-dropdown
                    v-if="canWrite"
                    trigger="click"
                    placement="bottom-end"
                    @command="onLineCommand($event, row)"
                  >
                    <el-button link class="op-more-btn">更多<span class="caret">▾</span></el-button>
                    <template #dropdown>
                      <el-dropdown-menu>
                        <el-dropdown-item command="deal" :disabled="row.status === 'void'">
                          {{ row.overrideAmount !== null ? '改一口价' : '调整金额' }}
                        </el-dropdown-item>
                        <el-dropdown-item v-if="!row.settled" command="receipt" :disabled="row.status === 'void'">
                          标记已收
                        </el-dropdown-item>
                        <el-dropdown-item v-if="row.receivedAmount > 0" command="undo" :disabled="row.status === 'void'">
                          撤销收款
                        </el-dropdown-item>
                      </el-dropdown-menu>
                    </template>
                  </el-dropdown>
                </div>
              </template>
            </el-table-column>
            <template #empty>
              <div class="empty">
                <b>该月没有出库明细</b>换个月份或客户筛选再看看
              </div>
            </template>
          </el-table>
        </div>
      </div>
      <div v-if="viewMode === 'batch' && batchRows.length" class="line-totals">
        <span>合计（不含作废）</span>
        <span>批次 <b>{{ batchTotals.batchCount }}</b></span>
        <span>出库 <b>{{ batchTotals.outboundCount }}</b> 笔</span>
        <span>体积 <b>{{ measure(batchTotals.volumeCbm) }}</b> m³</span>
        <span>系统仓租 <b>{{ money(batchTotals.systemRent) }}</b></span>
        <span>结算金额 <b>{{ money(batchTotals.settleAmount) }}</b></span>
        <span>差额 <b>{{ money(batchTotals.diff) }}</b></span>
        <span>杂费 <b>{{ money(batchTotals.feeTotal) }}</b></span>
        <span>未收租金 <b class="unpaid-text">{{ money(batchTotals.unreceived) }}</b></span>
        <span>杂费未收 <b class="unpaid-text">{{ money(batchTotals.feeUnpaid) }}</b></span>
        <span class="muted">在库预估 {{ money(batchTotals.pendingRent) }}（不计入）</span>
      </div>
      <div v-if="viewMode === 'flat' && lineRows.length" class="line-totals">
        <span>合计（不含作废）</span>
        <span>出库 <b>{{ lineTotals.count }}</b> 笔</span>
        <span>体积 <b>{{ measure(lineTotals.volumeCbm) }}</b> m³</span>
        <span>系统仓租 <b>{{ money(lineTotals.systemRent) }}</b></span>
        <span>结算金额 <b>{{ money(lineTotals.settleAmount) }}</b></span>
        <span>差额 <b>{{ money(lineTotals.diff) }}</b></span>
        <span>本单杂费 <b>{{ money(lineTotals.feeTotal) }}</b></span>
        <span>未收租金 <b class="unpaid-text">{{ money(lineTotals.unreceived) }}</b></span>
        <span>杂费未收 <b class="unpaid-text">{{ money(lineTotals.feeUnpaid) }}</b></span>
      </div>
    </div>

    <el-alert
      v-if="feeError"
      :title="feeError"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" plain class="retry-button" @click="loadFees">重试</el-button>
    </el-alert>

    <div class="card">
      <div class="card-h">
        <h2>杂费台账</h2>
        <span class="hint">共 {{ feeTotalCount }} 笔 · 入库 / 出库 / 其他杂费</span>
      </div>
      <div class="card-b">
        <div class="filters" style="margin-bottom: 0">
          <el-select v-model="feeFilters.customerId" placeholder="全部客户" clearable filterable style="width: 180px">
            <el-option v-for="item in customers" :key="item.id" :label="item.name" :value="item.id" />
          </el-select>
          <el-date-picker
            v-model="feeFilters.month"
            type="month"
            value-format="YYYY-MM"
            placeholder="全部月份"
            clearable
            style="width: 150px"
          />
          <el-select v-model="feeFilters.paid" placeholder="全部收费状态" clearable style="width: 140px">
            <el-option label="未结清" :value="0" />
            <el-option label="已结清" :value="1" />
          </el-select>
          <el-select v-model="feeFilters.direction" placeholder="全部方向" clearable style="width: 120px">
            <el-option label="应收" value="receivable" />
            <el-option label="应付" value="payable" />
          </el-select>
          <el-input
            v-model="feeFilters.keyword"
            placeholder="单号 / 项目 / 备注"
            clearable
            style="width: 200px"
            @keyup.enter="onFeeSearch"
            @clear="onFeeSearch"
          />
          <el-button type="primary" plain @click="onFeeSearch">查询</el-button>
          <el-button @click="onFeeReset">重置</el-button>
        </div>
      </div>
      <div class="card-b flush">
        <el-table v-loading="feeLoading" :data="fees" size="small">
          <el-table-column prop="feeNo" label="单号" width="158" class-name="mono" />
          <el-table-column prop="customerName" label="客户" min-width="112" show-overflow-tooltip />
          <el-table-column label="类别" width="82">
            <template #default="{ row }">
              <span
                class="pill"
                :class="row.category === 'in' ? 'info' : row.category === 'out' ? 'ok' : 'mute'"
              >
                {{ categoryLabel(row.category) }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="方向" width="72">
            <template #default="{ row }">
              <span class="pill" :class="row.direction === 'payable' ? 'wait' : 'info'">
                {{ row.direction === 'payable' ? '应付' : '应收' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column prop="supplier" label="供应商" min-width="110" show-overflow-tooltip />
          <el-table-column prop="item" label="费用项目" min-width="122" show-overflow-tooltip />
          <el-table-column label="金额 / 已核销" width="128" align="right">
            <template #default="{ row }">
              <span class="amount">{{ money(row.amount) }}</span>
              <span v-if="row.paidAmount > 0" class="muted"> / {{ money(row.paidAmount) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="状态" width="88">
            <template #default="{ row }">
              <span class="pill" :class="row.paid === 1 ? 'ok' : row.paidAmount > 0 ? 'wait' : 'mute'">
                {{ row.paid === 1 ? '已结清' : row.paidAmount > 0 ? '部分' : '未结' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column prop="feeDate" label="费用日期" width="106" class-name="mono" />
          <el-table-column prop="note" label="备注" min-width="118" show-overflow-tooltip />
          <el-table-column label="结算单号" width="118">
            <template #default="{ row }">{{ row.settleRef || '—' }}</template>
          </el-table-column>
          <el-table-column v-if="canWrite" label="操作" width="220" fixed="right">
            <template #default="{ row }">
              <el-button v-if="row.paid === 0" link type="primary" @click="openSettle(row)">
                核销
              </el-button>
              <el-button v-if="row.paid === 0" link type="success" @click="markPaid(row)">
                整笔已收/已付
              </el-button>
              <el-button link type="primary" @click="openAdjust(row)">一口价</el-button>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无杂费记录</b>调整筛选后再看</div>
          </template>
        </el-table>
      </div>
      <div class="pager">
        <el-pagination
          layout="total, sizes, prev, pager, next"
          :total="feeTotalCount"
          :current-page="feePage"
          :page-size="feePageSize"
          :page-sizes="[10, 20, 50, 100]"
          @current-change="onFeePageChange"
          @size-change="onFeeSizeChange"
        />
      </div>
    </div>

    <el-dialog v-model="settleVisible" title="按金额核销 / 付款" width="480px" :close-on-click-modal="false">
      <el-form ref="settleFormRef" :model="settleForm" :rules="settleRules" label-width="100px">
        <el-form-item label="杂费单号">
          <span class="mono">{{ settlingFee?.feeNo }}</span>
        </el-form-item>
        <el-form-item label="未结金额">
          <span class="amount">{{ money(settlingFee ? settlingFee.amount - settlingFee.paidAmount : 0) }} 元</span>
        </el-form-item>
        <el-form-item label="本次金额" prop="amount">
          <el-input-number v-model="settleForm.amount" :min="0.01" :precision="2" :step="10" style="width: 100%" />
        </el-form-item>
        <el-form-item label="备注">
          <el-input v-model="settleForm.note" placeholder="选填，如 收款流水号" maxlength="128" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="settleVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitSettle">确认核销</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog v-model="adjustVisible" title="一口价调整" width="480px" :close-on-click-modal="false">
      <el-form ref="adjustFormRef" :model="adjustForm" :rules="adjustRules" label-width="90px">
        <el-form-item label="杂费单号">
          <span class="mono">{{ adjustingFee?.feeNo }}</span>
        </el-form-item>
        <el-form-item label="调整金额" prop="amount">
          <el-input-number v-model="adjustForm.amount" :min="0" :precision="2" :step="10" />
        </el-form-item>
        <el-form-item label="调整原因" prop="reason">
          <el-input v-model="adjustForm.reason" placeholder="请填写调整原因" maxlength="128" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="adjustVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitAdjust">确认调整</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog
      v-model="billVisible"
      :title="billTitle"
      width="960px"
      top="6vh"
      class="bill-dialog"
      :close-on-click-modal="false"
    >
      <div v-loading="billMode === 'batch' ? batchBillLoading : billLoading" class="bill-stage">
        <el-alert
          v-if="billMode === 'batch' && batchBillError"
          :title="batchBillError"
          type="error"
          :closable="false"
          show-icon
          class="page-alert"
        >
          <el-button size="small" plain class="retry-button" @click="loadBatchBill">重试</el-button>
        </el-alert>

        <article v-else-if="billMode === 'batch' && batchBill" class="bill-doc">
          <header class="bill-hero">
            <div class="bill-brand">
              <span class="bill-brand-mark">华</span>
              <span class="bill-brand-text">
                <b>华荣仓储</b>
                <i>HUARONG · 批次结算单</i>
              </span>
              <span class="bill-flag" :class="batchBillFlagClass">{{ batchBillFlagText }}</span>
            </div>

            <div class="bill-party">
              <div>
                <div class="bill-kicker">客户 / CUSTOMER</div>
                <h2>
                  {{ batchBill.customerName }}
                  <em v-if="batchBill.customerAlias">{{ batchBill.customerAlias }}</em>
                </h2>
                <p>
                  {{ batchBill.productName }}
                  <span class="bill-sep">·</span>柜号 {{ batchBill.containerNo || '无柜号' }}
                  <span class="bill-sep">·</span>唛头 {{ batchBill.markNo || '—' }}
                </p>
                <p class="bill-scope">
                  账期 {{ batchBill.month }} · 仅汇总本期该批次出库单；批次总量不二次计价
                </p>
              </div>
              <div class="bill-amount">
                <span>应收合计</span>
                <b>¥{{ money(batchBill.total) }}</b>
                <small v-if="batchBill.unreceived > 0">待收 ¥{{ money(batchBill.unreceived) }}</small>
                <small v-else>已结清</small>
              </div>
            </div>

            <div class="bill-metas">
              <div class="bill-meta">
                <span>批次 / 入库单</span>
                <b class="mono">{{ batchBill.batchNo }}</b>
              </div>
              <div class="bill-meta">
                <span>入库日期</span>
                <b class="mono">{{ batchBill.inboundAt }}</b>
              </div>
              <div class="bill-meta">
                <span>仓库 / 库位</span>
                <b>{{ batchBill.warehouseCode }} · {{ batchBill.slotCode }}</b>
              </div>
              <div class="bill-meta">
                <span>计费方案</span>
                <b>{{ batchBill.rateName || '—' }} · {{ money(batchBill.unitPrice) }} 元/m³/天</b>
              </div>
            </div>
          </header>

          <div class="bill-metrics">
            <div class="bill-metric">
              <div class="bill-metric-lb"><i class="is-green" />本批出库</div>
              <div class="bill-metric-v">{{ batchBill.outboundCount - batchBill.voidCount }}<small>笔</small></div>
              <div class="bill-metric-sub">
                共 {{ batchBill.boxes }} 箱<template v-if="batchBill.voidCount > 0">
                  · 作废 {{ batchBill.voidCount }} 笔不计</template>
              </div>
            </div>
            <div class="bill-metric">
              <div class="bill-metric-lb"><i class="is-gold" />出库体积</div>
              <div class="bill-metric-v">{{ measure(batchBill.volumeCbm) }}<small>m³</small></div>
              <div class="bill-metric-sub">
                原始入库 {{ measure(batchBill.originalCbm) }} m³ · 剩余
                {{ measure(batchBill.remainingCbm) }} m³
              </div>
            </div>
            <div class="bill-metric">
              <div class="bill-metric-lb"><i class="is-brand" />计费分段</div>
              <div class="bill-metric-v">{{ batchBill.outboundCount - batchBill.voidCount }}<small>段</small></div>
              <div class="bill-metric-sub">每段单独判断免租 · 免租 {{ batchBill.freeDays }} 天</div>
            </div>
          </div>

          <section v-if="batchBill.lines.length" class="bill-lines">
            <div class="bill-lines-hd">
              <b>分段计费明细</b>
              <span>每次出库单独判断免租、单独计费，再逐笔加总</span>
            </div>
            <table class="bill-table">
              <thead>
                <tr>
                  <th>出库单</th>
                  <th>出库日期</th>
                  <th class="num">在库</th>
                  <th class="num">免租</th>
                  <th class="num">计费</th>
                  <th class="num">体积 m³</th>
                  <th class="num">系统仓租</th>
                  <th class="num">结算金额</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="line in batchBill.lines"
                  :key="line.outboundId"
                  :class="{ 'is-void': line.status === 'void' }"
                >
                  <td>
                    <el-button
                      link
                      type="primary"
                      :disabled="line.status === 'void'"
                      @click="openOutboundFromBatch(line.outboundId)"
                    >
                      {{ line.outNo }}
                    </el-button>
                    <div v-if="line.status === 'void'" class="muted">已作废，不计入</div>
                    <div v-else class="muted">{{ line.boxes }} 箱</div>
                  </td>
                  <td class="mono">{{ line.outAt }}</td>
                  <td class="num">{{ line.days }}</td>
                  <td class="num">{{ line.freeDays }}</td>
                  <td class="num">
                    <b>{{ line.chargeDays }}</b>
                    <div v-if="line.chargeDays === 0" class="muted">免租期内</div>
                  </td>
                  <td class="num">{{ measure(line.volumeCbm) }}</td>
                  <td class="num">{{ money(line.systemRent) }}</td>
                  <td class="num">
                    {{ money(line.settleAmount) }}
                    <div v-if="line.overrideReason" class="muted">一口价</div>
                  </td>
                </tr>
              </tbody>
              <tfoot>
                <tr>
                  <td colspan="5">合计（不含作废）</td>
                  <td class="num">{{ measure(batchBill.volumeCbm) }}</td>
                  <td class="num">{{ money(batchBill.systemRent) }}</td>
                  <td class="num">{{ money(batchBill.settleAmount) }}</td>
                </tr>
              </tfoot>
            </table>
            <div v-if="batchBill.voidNos.length" class="muted void-note">
              作废单 {{ batchBill.voidNos.join('、') }} 保留追溯，金额不计入本账单。
            </div>
          </section>

          <section class="bill-lines">
            <div class="bill-lines-hd">
              <b>费用汇总</b>
              <span>仓租锁定 + 本批杂费，应付代垫单列</span>
            </div>
            <div class="bill-line">
              <span>
                系统仓租合计
                <small>{{ batchBill.outboundCount - batchBill.voidCount }} 段出库逐笔计费加总</small>
              </span>
              <b>¥{{ money(batchBill.systemRent) }}</b>
            </div>
            <div
              v-for="line in batchAdjustments"
              :key="line.outboundId"
              class="bill-line"
              :class="line.diff > 0 ? 'is-disc' : 'is-surcharge'"
            >
              <span>
                客户结算价调整
                <small>{{ line.outNo }} · {{ line.overrideReason || (line.diff > 0 ? '让利' : '加收') }}</small>
              </span>
              <b>{{ line.diff > 0 ? '−' : '+' }}¥{{ money(Math.abs(line.diff)) }}</b>
            </div>
            <div class="bill-line">
              <span>
                本批杂费
                <small v-if="batchBill.fees.length">
                  {{ batchBill.fees.length }} 笔：{{ batchFeeItems }}
                </small>
                <small v-else>本批无应收杂费</small>
              </span>
              <b>¥{{ money(batchBill.feeTotal) }}</b>
            </div>
            <div v-if="batchBill.payableTotal > 0" class="bill-line is-payable">
              <span>应付杂费<small>代垫应付，不计入应收合计</small></span>
              <b>¥{{ money(batchBill.payableTotal) }}</b>
            </div>
            <div class="bill-line is-total">
              <span>应收合计</span>
              <b>¥{{ money(batchBill.total) }}</b>
            </div>
            <div class="bill-line is-upper">
              <span>人民币（大写）</span>
              <b>{{ rmbUpper(batchBill.total) }}</b>
            </div>
            <div class="bill-payline">
              <span>
                已收租金 <b>¥{{ money(batchBill.receivedAmount) }}</b>
              </span>
              <span :class="batchBill.unreceived > 0 ? 'due' : ''">
                {{ batchBill.unreceived > 0 ? `未收 ¥${money(batchBill.unreceived)}` : '已全部结清' }}
              </span>
            </div>
          </section>

          <div class="stock-card">
            <div class="stock-hd">在库余量 / 不计入本期应收</div>
            <div class="stock-body">
              <div>
                <span>剩余体积</span><b>{{ measure(batchBill.remainingCbm) }} m³</b>
              </div>
              <div><span>剩余箱数</span><b>{{ batchBill.remainingBoxes }} 箱</b></div>
              <div>
                <span>至账期末预估</span><b>¥{{ money(batchBill.pendingRent) }}</b>
              </div>
            </div>
            <p>
              剩余货未出库，按同一费率与免租规则估算，仅作参考；实际以出库时锁定金额为准，
              <b>不计入本账单应收合计</b>。
            </p>
          </div>

          <div class="bill-calc">
            <div class="bill-calc-main">
              <span class="bill-calc-lb">计费口径</span>
              <b>{{ money(batchBill.systemRent) }}</b><i>系统仓租</i>
              <i class="op">=</i><b>{{ money(batchBill.settleAmount) }}</b><i>结算</i>
              <i class="op">+</i><b>¥{{ money(batchBill.feeTotal) }}</b><i>杂费</i>
              <i class="op">=</i><b class="rs">¥{{ money(batchBill.total) }}</b>
            </div>
            <div class="bill-calc-note">
              逐单计费后加总，不使用「批次总量 × 最后一次天数」的算法；免租按每段在库天数分别判断。
            </div>
          </div>

          <div class="check-strip">
            口径校验：{{ batchBill.outboundCount - batchBill.voidCount }} 张出库单结算合计
            ¥{{ money(batchBill.settleAmount) }} + 本批杂费 ¥{{ money(batchBill.feeTotal) }} =
            本批应收 ¥{{ money(batchBill.total) }}；与出库明细、客户汇总一致（作废与在库预估除外）。
          </div>

          <div class="bill-footnote">
            本账单仅含 {{ batchBill.month }} 账期；只含挂在本批出库单上的杂费，客户级 / 入库现场杂费见客户月结单。
            批次账单是出库单账单的汇总视图，<b>不新增批次级结算实体</b>；调价、收款、撤销请回到对应出库单操作。
          </div>
        </article>

        <div
          v-else-if="billMode === 'batch' && !batchBillLoading && !batchBillError"
          class="bill-empty"
        >
          <b>暂无批次账单数据</b>
          <span>该批次可能已删除，请刷新后重试</span>
        </div>

        <template v-else>
        <el-alert
          v-if="billError"
          :title="billError"
          type="error"
          :closable="false"
          show-icon
          class="page-alert"
        >
          <el-button size="small" plain class="retry-button" @click="loadBill">重试</el-button>
        </el-alert>

        <article v-else-if="bill" class="bill-doc">
          <header class="bill-hero">
            <div class="bill-brand">
              <span class="bill-brand-mark">华</span>
              <span class="bill-brand-text">
                <b>华荣仓储</b>
                <i>HUARONG · 仓租结算单</i>
              </span>
              <span class="bill-flag" :class="billFlagClass">{{ billFlagText }}</span>
            </div>

            <div class="bill-party">
              <div>
                <div class="bill-kicker">客户 / CUSTOMER</div>
                <h2>
                  {{ bill.customerName }}
                  <em v-if="bill.customerAlias">{{ bill.customerAlias }}</em>
                </h2>
                <p>
                  {{ bill.productName }}
                  <span class="bill-sep">·</span>柜号 {{ bill.containerNo || '无柜号' }}
                  <span class="bill-sep">·</span>唛头 {{ bill.markNo || '—' }}
                </p>
              </div>
              <div class="bill-amount">
                <span>应收合计</span>
                <b>¥{{ money(bill.total) }}</b>
                <small v-if="bill.unreceived > 0">待收 ¥{{ money(bill.unreceived) }}</small>
                <small v-else>已结清</small>
              </div>
            </div>

            <div class="bill-metas">
              <div class="bill-meta">
                <span>出库单</span>
                <b class="mono">{{ bill.outNo }}</b>
              </div>
              <div class="bill-meta">
                <span>出库时间</span>
                <b class="mono">{{ shortTime(bill.outAt) }}</b>
              </div>
              <div class="bill-meta">
                <span>仓库</span>
                <b>{{ bill.warehouseCode }} {{ bill.warehouseName }}</b>
              </div>
              <div class="bill-meta">
                <span>计费方案</span>
                <b>{{ bill.rateName || '—' }}</b>
              </div>
            </div>
          </header>

          <div class="bill-metrics">
            <div class="bill-metric">
              <div class="bill-metric-lb"><i class="is-green" />出库体积</div>
              <div class="bill-metric-v">{{ measure(bill.volumeCbm) }}<small>m³</small></div>
              <div class="bill-metric-sub">共 {{ bill.boxes }} 箱 · 重量 {{ measure(bill.weightTon) }} 吨</div>
            </div>
            <div class="bill-metric">
              <div class="bill-metric-lb"><i class="is-gold" />计费天数</div>
              <div class="bill-metric-v">{{ bill.chargeDays }}<small>天</small></div>
              <div class="bill-metric-sub">在库 {{ bill.days }} 天 · 免租 {{ bill.freeDays }} 天</div>
            </div>
            <div class="bill-metric">
              <div class="bill-metric-lb"><i class="is-brand" />计费单价</div>
              <div class="bill-metric-v">{{ money(bill.unitPrice) }}<small>{{ billUnitText }}</small></div>
              <div class="bill-metric-sub">计费基数 {{ billBasisText }} · 已收 ¥{{ money(bill.receivedAmount) }}</div>
            </div>
          </div>

          <section class="bill-lines">
            <div class="bill-lines-hd">
              <b>结算明细</b>
              <span>仓租于出库时按计费方案锁定，杂费按本单实际发生列示</span>
            </div>

            <div class="bill-line">
              <span>系统仓租<small>按计费方案 {{ bill.rateName || '—' }} 计算</small></span>
              <b>¥{{ money(bill.systemRent) }}</b>
            </div>

            <div
              v-if="bill.diff !== 0"
              class="bill-line"
              :class="bill.diff > 0 ? 'is-disc' : 'is-surcharge'"
            >
              <span>
                客户结算价调整
                <small>{{ bill.overrideReason || (bill.diff > 0 ? '让利' : '加收') }}</small>
              </span>
              <b>{{ bill.diff > 0 ? '−' : '+' }}¥{{ money(Math.abs(bill.diff)) }}</b>
            </div>

            <div class="bill-line">
              <span>
                本单杂费
                <small v-if="billReceivableFees.length">
                  {{ billReceivableFees.length }} 笔：{{ billFeeItems }}
                </small>
                <small v-else>本单无应收杂费</small>
              </span>
              <b>¥{{ money(bill.feeTotal) }}</b>
            </div>

            <div class="bill-line">
              <span>
                已收杂费
                <small>
                  已收 ¥{{ money(round2(bill.feeTotal - bill.feeUnpaid)) }} · 未收
                  ¥{{ money(bill.feeUnpaid) }}
                </small>
              </span>
              <b>¥{{ money(round2(bill.feeTotal - bill.feeUnpaid)) }}</b>
            </div>

            <div v-if="bill.payableTotal > 0" class="bill-line is-payable">
              <span>应付杂费<small>代垫应付，不计入应收合计</small></span>
              <b>¥{{ money(bill.payableTotal) }}</b>
            </div>

            <div class="bill-line is-total">
              <span>应收合计</span>
              <b>¥{{ money(bill.total) }}</b>
            </div>

            <div class="bill-line is-upper">
              <span>人民币（大写）</span>
              <b>{{ rmbUpper(bill.total) }}</b>
            </div>
          </section>

          <div class="bill-calc">
            <div class="bill-calc-main">
              <span class="bill-calc-lb">计费口径</span>
              <b>{{ money(bill.unitPrice) }}</b><i>{{ billUnitText }}</i>
              <i class="op">×</i><b>{{ bill.chargeDays }}</b><i>天</i>
              <i class="op">×</i><b>{{ billBasisValue }}</b><i>{{ billBasisUnit }}</i>
              <i class="op">=</i><b class="rs">¥{{ money(bill.systemRent) }}</b>
            </div>
            <div class="bill-calc-note">
              调整后 ¥{{ money(bill.settleAmount) }} + 应收杂费 ¥{{ money(bill.feeTotal) }} =
              应收合计 ¥{{ money(bill.total) }}
            </div>
          </div>

          <div v-if="bill.batchId" class="batch-ref">
            本单属于批次 <b class="mono">{{ bill.batchNo }}</b>
            <el-button link type="primary" @click="openBatchBillById(bill.batchId)">
              查看批次账单
            </el-button>
          </div>
        </article>

        <div v-else-if="!billLoading && !billError" class="bill-empty">
          <b>暂无账单数据</b>
          <span>该出库单可能已被删除，请刷新后重试</span>
        </div>
        </template>
      </div>
      <template #footer>
        <div class="dialog-footer">
          <span class="bill-foot-tip">
            {{
              billMode === 'batch'
                ? '批次账单为出库单账单汇总视图，调价与收款请回到对应出库单'
                : '可直接截图发送给客户，金额与明细以本单为准'
            }}
          </span>
          <el-button plain :disabled="!bill && !batchBill" @click="printBill">打印 / 另存</el-button>
          <el-button @click="billVisible = false">关闭</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog v-model="dealVisible" title="改一口价" width="480px" :close-on-click-modal="false">
      <el-form ref="dealFormRef" :model="dealForm" :rules="dealRules" label-width="96px">
        <el-form-item label="出库单">
          <span class="mono">{{ dealingLine?.outNo }}</span>
        </el-form-item>
        <el-form-item label="系统仓租">
          <span class="amount">{{ money(dealingLine?.systemRent ?? 0) }} 元</span>
        </el-form-item>
        <el-form-item label="结算金额" prop="amount">
          <el-input-number
            v-model="dealForm.amount"
            :min="0"
            :precision="2"
            :step="10"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item label="调整原因" prop="reason">
          <el-input
            v-model="dealForm.reason"
            placeholder="请填写调整原因，如 老客户让利"
            maxlength="128"
          />
        </el-form-item>
        <el-form-item v-if="dealingLine?.overrideAmount != null" label="当前一口价">
          <span class="amount">{{ money(dealingLine?.settleAmount ?? 0) }} 元</span>
          <el-button link type="primary" :loading="submitting" @click="restoreSettle">
            恢复系统金额
          </el-button>
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="dealVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitDeal">确认调整</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog v-model="receiptVisible" title="标记已收" width="460px" :close-on-click-modal="false">
      <el-form ref="receiptFormRef" :model="receiptForm" :rules="receiptRules" label-width="96px">
        <el-form-item label="出库单">
          <span class="mono">{{ receiptingLine?.outNo }}</span>
        </el-form-item>
        <el-form-item label="结算金额">
          <span class="amount">{{ money(receiptingLine?.settleAmount ?? 0) }} 元</span>
        </el-form-item>
        <el-form-item label="未收金额">
          <span class="amount">{{ money(receiptOutstanding) }} 元</span>
        </el-form-item>
        <el-form-item label="本次收款" prop="amount">
          <el-input-number
            v-model="receiptForm.amount"
            :min="0.01"
            :max="receiptOutstanding"
            :precision="2"
            :step="10"
            style="width: 100%"
          />
        </el-form-item>
        <div class="muted" style="padding-left: 96px">
          允许部分收款；默认按未收金额收清。
        </div>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="receiptVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitReceipt">确认收款</el-button>
        </div>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import type { FormInstance, FormRules, TableInstance } from 'element-plus'
import {
  adjustFee,
  getBatchBill,
  getOutboundBill,
  getReconBatches,
  getReconLines,
  getReconSummary,
  listCustomers,
  listFees,
  markReceipt,
  reverseReceipt,
  setSettleOverride,
  settleFee,
  updateFee,
  type BatchBill,
  type Customer,
  type Fee,
  type OutboundBill,
  type ReconBatch,
  type ReconBatchTotals,
  type ReconCustomer,
  type ReconLine,
  type ReconLineTotals
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage, measure, money, monthText, newRequestId, rmbUpper } from '../utils/format'

const canWrite = computed(() => hasPermission('recon:write'))

const month = ref(monthText())
const reconRows = ref<ReconCustomer[]>([])
const reconLoading = ref(false)
const reconError = ref('')

// 仅用于 KPI 与占比条的展示合计，数据口径与表格一致
const reconTotals = computed(() => {
  const rows = reconRows.value
  return {
    customers: rows.length,
    outboundRent: rows.reduce((sum, row) => sum + row.outboundRent, 0),
    feeTotal: rows.reduce((sum, row) => sum + row.feeTotal, 0),
    feeUnpaid: rows.reduce((sum, row) => sum + row.feeUnpaid, 0),
    feePayableUnpaid: rows.reduce((sum, row) => sum + row.feePayableUnpaid, 0),
    pendingRent: rows.reduce((sum, row) => sum + row.pendingRent, 0),
    total: rows.reduce((sum, row) => sum + row.total, 0),
    max: Math.max(0, ...rows.map((row) => row.total))
  }
})

// ---- 出库明细 ----
const lineRows = ref<ReconLine[]>([])
const lineLoading = ref(false)
const lineError = ref('')
const lineCustomerId = ref<number | undefined>(undefined)
const lineTotals = ref<ReconLineTotals>(emptyLineTotals())
const exporting = ref(false)

function emptyLineTotals(): ReconLineTotals {
  return {
    count: 0,
    volumeCbm: 0,
    systemRent: 0,
    settleAmount: 0,
    diff: 0,
    feeTotal: 0,
    feeUnpaid: 0,
    receivedAmount: 0,
    unreceived: 0
  }
}

// ---- 按批次视图 ----
const viewMode = ref<'batch' | 'flat'>('batch')
const batchRows = ref<ReconBatch[]>([])
const batchLoading = ref(false)
const batchError = ref('')
const batchTotals = ref<ReconBatchTotals>(emptyBatchTotals())
const batchTableRef = ref<TableInstance>()
const listCardRef = ref<HTMLElement | null>(null)
const expandedBatches = ref<number[]>([])
const showVoid = ref(true)
/** 列宽按内容区实测宽度换算百分比，1440 满宽不留白，窄屏保持 min-width 横向滚动。 */
const listWidth = ref(1150)
const LIST_MIN_WIDTH = 1140
let listObserver: ResizeObserver | null = null

const viewHint = computed(() =>
  viewMode.value === 'batch'
    ? '先看批次合计，点开看每次出库；账单可按批次出，也可按出库单出'
    : '平铺视图保留会计核对习惯；金额与批次树完全同口径'
)

function emptyBatchTotals(): ReconBatchTotals {
  return {
    batchCount: 0,
    outboundCount: 0,
    voidCount: 0,
    volumeCbm: 0,
    systemRent: 0,
    settleAmount: 0,
    diff: 0,
    feeTotal: 0,
    feeUnpaid: 0,
    receivedAmount: 0,
    unreceived: 0,
    pendingRent: 0
  }
}

function colW(percent: number): number {
  return Math.floor((listWidth.value * percent) / 100)
}

/** 除操作列外的列宽百分比；操作列吸收取整余量，保证合计恰好等于内容区宽度、1440 下无右侧空白。 */
const BATCH_COL_PERCENTS = [19, 10, 7, 9, 5.5, 7, 7.5, 6.5, 7, 8.5]
const FLAT_COL_PERCENTS = [12, 9.5, 9, 4.5, 7, 7.5, 5, 6.5, 7, 6, 6.5, 7.5]

function fillW(percents: number[]): number {
  return listWidth.value - percents.reduce((sum, percent) => sum + colW(percent), 0)
}

function observeListWidth() {
  const el = listCardRef.value
  if (!el) return
  const apply = () => {
    listWidth.value = Math.max(LIST_MIN_WIDTH, el.clientWidth)
  }
  apply()
  listObserver?.disconnect()
  listObserver = new ResizeObserver(apply)
  listObserver.observe(el)
}

onMounted(() => {
  void nextTick(observeListWidth)
})

onBeforeUnmount(() => {
  listObserver?.disconnect()
})

/** 关闭「显示作废单」时子行过滤，父行保留并继续提示含作废。 */
const batchTableRows = computed(() =>
  batchRows.value.map((batch) => ({
    ...batch,
    lines: showVoid.value
      ? batch.lines
      : batch.lines.filter((line) => line.status !== 'void')
  }))
)

const flatRows = computed(() =>
  showVoid.value ? lineRows.value : lineRows.value.filter((line) => line.status !== 'void')
)

const lineSeqMap = computed(() => {
  const map = new Map<number, number>()
  const groups = new Map<number, ReconLine[]>()
  if (viewMode.value === 'batch') {
    for (const batch of batchRows.value) groups.set(batch.batchId, batch.lines)
  } else {
    for (const line of lineRows.value) {
      const list = groups.get(line.batchId) ?? []
      list.push(line)
      groups.set(line.batchId, list)
    }
  }
  for (const list of groups.values()) {
    list.forEach((line, index) => map.set(line.outboundId, index + 1))
  }
  return map
})

function lineSeq(outboundId: number): number {
  return lineSeqMap.value.get(outboundId) ?? 1
}

function batchRowKey(row: ReconBatch | ReconLine): string {
  return 'lines' in row ? `b${row.batchId}` : `o${row.outboundId}`
}

function batchRowClass({ row }: { row: ReconBatch | ReconLine }): string {
  if ('lines' in row) return 'batch-parent-row'
  return row.status === 'void' ? 'batch-child-row is-void' : 'batch-child-row'
}

function shortDay(value: string): string {
  return value ? value.slice(5) : '—'
}

function isBatchExpanded(batchId: number): boolean {
  return expandedBatches.value.includes(batchId)
}

/** 树表 expand-change 的第二参是「该行是否展开」的布尔值，展开全部时按行累加。 */
function onBatchExpand(row: ReconBatch, expanded: boolean | ReconBatch[]) {
  if (Array.isArray(expanded)) {
    expandedBatches.value = expanded.map((item) => item.batchId)
    return
  }
  const id = row.batchId
  const set = new Set(expandedBatches.value)
  if (expanded) {
    set.add(id)
  } else {
    set.delete(id)
  }
  expandedBatches.value = Array.from(set)
}

function toggleBatch(row: ReconBatch) {
  batchTableRef.value?.toggleRowExpansion(row)
}

function expandAllBatches() {
  batchTableRows.value.forEach((row) => batchTableRef.value?.toggleRowExpansion(row, true))
}

function collapseAllBatches() {
  batchTableRows.value.forEach((row) => batchTableRef.value?.toggleRowExpansion(row, false))
}

const billVisible = ref(false)
const billLoading = ref(false)
const billError = ref('')
const bill = ref<OutboundBill | null>(null)
const billOutboundId = ref<number | null>(null)

// 双粒度账单：出库单账单与批次账单可在同一弹层互跳。
const billMode = ref<'outbound' | 'batch'>('outbound')
const billBatchId = ref<number | null>(null)
const batchBill = ref<BatchBill | null>(null)
const batchBillLoading = ref(false)
const batchBillError = ref('')

const billTitle = computed(() => {
  if (billMode.value === 'batch') {
    return batchBill.value ? `${batchBill.value.batchNo} · 批次账单` : '批次账单'
  }
  return bill.value ? `${bill.value.outNo} · 出库单账单` : '出库单账单'
})

const batchBillFlagText = computed(() => {
  const data = batchBill.value
  if (!data) return ''
  if (data.status === 'void') return '批次已作废'
  return data.unreceived > 0 ? '待收款' : '已结清'
})

const batchBillFlagClass = computed(() => {
  const data = batchBill.value
  if (!data) return ''
  if (data.status === 'void') return 'is-void'
  return data.unreceived > 0 ? 'is-due' : 'is-paid'
})

const batchAdjustments = computed(() =>
  (batchBill.value?.lines ?? []).filter((line) => line.status !== 'void' && line.diff !== 0)
)

const batchFeeItems = computed(() =>
  (batchBill.value?.fees ?? [])
    .filter((fee) => fee.direction === 'receivable')
    .map((fee) => fee.item)
    .join('、')
)

const billReceivableFees = computed(() =>
  (bill.value?.fees ?? []).filter((fee) => fee.direction === 'receivable')
)

const billFeeItems = computed(() => billReceivableFees.value.map((fee) => fee.item).join('、'))

const billFlagText = computed(() => {
  const data = bill.value
  if (!data) return ''
  if (data.status === 'void') return '已作废'
  return data.unreceived > 0 ? '待收款' : '已收款'
})

const billFlagClass = computed(() => {
  const data = bill.value
  if (!data) return ''
  if (data.status === 'void') return 'is-void'
  return data.unreceived > 0 ? 'is-due' : 'is-paid'
})

const billUnitText = computed(() =>
  bill.value?.billingUnit === 'ton_day' ? '元/吨/天' : '元/m³/天'
)

const billBasisUnit = computed(() => (bill.value?.billingUnit === 'ton_day' ? '吨' : 'm³'))

const billBasisValue = computed(() => {
  const data = bill.value
  if (!data) return '0.000'
  return measure(data.billingUnit === 'ton_day' ? data.weightTon : data.volumeCbm)
})

const billBasisText = computed(() => `${billBasisValue.value} ${billBasisUnit.value}`)

const dealVisible = ref(false)
const dealingLine = ref<ReconLine | null>(null)
const dealFormRef = ref<FormInstance>()
const dealRequestId = ref(newRequestId())
const dealForm = reactive({ amount: 0, reason: '' })
const dealRules: FormRules = {
  amount: [{ required: true, message: '请输入结算金额', trigger: 'blur' }],
  reason: [{ required: true, message: '请填写调整原因', trigger: 'blur' }]
}

const receiptVisible = ref(false)
const receiptingLine = ref<ReconLine | null>(null)
const receiptFormRef = ref<FormInstance>()
const receiptRequestId = ref(newRequestId())
const receiptForm = reactive({ amount: 0 })
const receiptRules: FormRules = {
  amount: [{ required: true, message: '请输入本次收款金额', trigger: 'blur' }]
}
const receiptOutstanding = computed(() =>
  round2((receiptingLine.value?.settleAmount ?? 0) - (receiptingLine.value?.receivedAmount ?? 0))
)

function round2(value: number): number {
  return Math.round(value * 100) / 100
}

function shortTime(value: string | null | undefined): string {
  if (!value) return ''
  return value.replace('T', ' ').slice(0, 16)
}

const customers = ref<Customer[]>([])

const fees = ref<Fee[]>([])
const feeTotalCount = ref(0)
const feePage = ref(1)
const feePageSize = ref(10)
const feeLoading = ref(false)
const feeError = ref('')
const feeFilters = reactive<{
  customerId: number | undefined
  month: string
  paid: number | undefined
  direction: string
  keyword: string
}>({
  customerId: undefined,
  month: '',
  paid: undefined,
  direction: '',
  keyword: ''
})

const submitting = ref(false)

const settleVisible = ref(false)
const settlingFee = ref<Fee | null>(null)
const settleFormRef = ref<FormInstance>()
const settleRequestId = ref(newRequestId())
const settleForm = reactive({ amount: 0, note: '' })
const settleRules: FormRules = {
  amount: [{ required: true, message: '请输入本次核销金额', trigger: 'blur' }]
}

const adjustVisible = ref(false)
const adjustingFee = ref<Fee | null>(null)
const adjustFormRef = ref<FormInstance>()
const adjustForm = reactive({ amount: 0, reason: '' })
const adjustRules: FormRules = {
  amount: [{ required: true, message: '请输入调整金额', trigger: 'blur' }],
  reason: [{ required: true, message: '请填写调整原因', trigger: 'blur' }]
}

function categoryLabel(category: string): string {
  switch (category) {
    case 'in':
      return '入库'
    case 'out':
      return '出库'
    default:
      return '其他'
  }
}

function reconSummaryMethod({ columns, data }: { columns: { property?: string }[]; data: ReconCustomer[] }) {
  return columns.map((column, index) => {
    if (index === 0) return '合计'
    const total = data.reduce((sum, row) => {
      switch (column.property) {
        case 'outboundRent':
          return sum + row.outboundRent
        case 'feeTotal':
          return sum + row.feeTotal
        case 'feeUnpaid':
          return sum + row.feeUnpaid
        case 'pendingRent':
          return sum + row.pendingRent
        case 'total':
          return sum + row.total
        default:
          return sum
      }
    }, 0)
    return money(total)
  })
}

async function loadRecon() {
  reconLoading.value = true
  reconError.value = ''
  try {
    const result = await getReconSummary(month.value)
    reconRows.value = result.customers
  } catch (e) {
    reconRows.value = []
    reconError.value = errorMessage(e, '对账汇总加载失败')
    ElMessage.error(reconError.value)
  } finally {
    reconLoading.value = false
  }
}

async function loadFees() {
  feeLoading.value = true
  feeError.value = ''
  try {
    const result = await listFees({
      page: feePage.value,
      pageSize: feePageSize.value,
      customerId: feeFilters.customerId,
      month: feeFilters.month,
      paid: feeFilters.paid,
      direction: feeFilters.direction || undefined,
      keyword: feeFilters.keyword.trim()
    })
    fees.value = result.items
    feeTotalCount.value = result.total
  } catch (e) {
    fees.value = []
    feeTotalCount.value = 0
    feeError.value = errorMessage(e, '杂费台账加载失败')
    ElMessage.error(feeError.value)
  } finally {
    feeLoading.value = false
  }
}

async function loadCustomers() {
  try {
    const result = await listCustomers({ page: 1, pageSize: 100 })
    customers.value = result.items
  } catch (e) {
    ElMessage.error(errorMessage(e, '客户下拉加载失败'))
  }
}

function onFeeSearch() {
  feePage.value = 1
  void loadFees()
}

function onFeeReset() {
  feeFilters.customerId = undefined
  feeFilters.month = ''
  feeFilters.paid = undefined
  feeFilters.direction = ''
  feeFilters.keyword = ''
  feePage.value = 1
  void loadFees()
}

function onFeePageChange(value: number) {
  feePage.value = value
  void loadFees()
}

function onFeeSizeChange(value: number) {
  feePageSize.value = value
  feePage.value = 1
  void loadFees()
}

async function loadBatches() {
  batchLoading.value = true
  batchError.value = ''
  try {
    const result = await getReconBatches({
      month: month.value,
      customerId: lineCustomerId.value
    })
    batchRows.value = result.batches
    batchTotals.value = result.totals
    expandedBatches.value = []
  } catch (e) {
    batchRows.value = []
    batchTotals.value = emptyBatchTotals()
    batchError.value = errorMessage(e, '批次明细加载失败')
    ElMessage.error(batchError.value)
  } finally {
    batchLoading.value = false
  }
}

/** 当前视图重新取数：切月、切客户、切视图都走这里，不整页刷新。 */
function loadActive() {
  return viewMode.value === 'batch' ? loadBatches() : loadLines()
}

function onViewChange() {
  void loadActive()
}

async function loadLines() {
  lineLoading.value = true
  lineError.value = ''
  try {
    const result = await getReconLines({
      month: month.value,
      customerId: lineCustomerId.value
    })
    lineRows.value = result.lines
    lineTotals.value = result.totals
  } catch (e) {
    lineRows.value = []
    lineTotals.value = emptyLineTotals()
    lineError.value = errorMessage(e, '出库明细加载失败')
    ElMessage.error(lineError.value)
  } finally {
    lineLoading.value = false
  }
}

/** 切月只重取数据，不整页刷新。 */
function onMonthChange() {
  void Promise.all([loadRecon(), loadActive()])
}

function reloadAll() {
  void Promise.all([loadRecon(), loadActive()])
}

function exportCurrent() {
  if (viewMode.value === 'batch') {
    void exportBatches()
    return
  }
  void exportLines()
}

async function exportBatches() {
  if (batchRows.value.length === 0) {
    ElMessage.warning('当前筛选条件没有可导出的批次明细')
    return
  }
  exporting.value = true
  try {
    const header = [
      '批次',
      '品名',
      '柜号',
      '客户',
      '仓库',
      '计费方式',
      '出库单数',
      '作废数',
      '首次出库',
      '末次出库',
      '体积(m³)',
      '系统仓租',
      '结算金额',
      '差额',
      '本批杂费',
      '未收租金',
      '在库余量(m³)',
      '在库预估(不计入)'
    ]
    const rows = batchRows.value.map((row) =>
      [
        row.batchNo,
        row.productName,
        row.containerNo,
        row.customerName,
        row.warehouseCode,
        row.rateName,
        row.outboundCount,
        row.voidCount,
        row.firstOutAt,
        row.lastOutAt,
        measure(row.volumeCbm),
        money(row.systemRent),
        money(row.settleAmount),
        money(row.diff),
        money(row.feeTotal),
        money(row.unreceived),
        measure(row.remainingCbm),
        money(row.pendingRent)
      ]
        .map(csvCell)
        .join(',')
    )
    const blob = new Blob([`\ufeff${[header.map(csvCell).join(','), ...rows].join('\r\n')}`], {
      type: 'text/csv;charset=utf-8;'
    })
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = `对账单_按批次_${month.value}.csv`
    document.body.appendChild(link)
    link.click()
    document.body.removeChild(link)
    URL.revokeObjectURL(url)
    ElMessage.success(`已导出 ${batchRows.value.length} 个批次`)
  } catch (e) {
    ElMessage.error(errorMessage(e, '导出失败'))
  } finally {
    exporting.value = false
  }
}

function csvCell(value: string | number): string {
  const text = String(value ?? '')
  return /[",\r\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text
}

async function exportLines() {
  if (lineRows.value.length === 0) {
    ElMessage.warning('当前筛选条件没有可导出的出库明细')
    return
  }
  exporting.value = true
  try {
    const header = [
      '出库单',
      '客户',
      '仓库',
      '计费方式',
      '出库日期',
      '体积(m³)',
      '系统仓租',
      '结算金额',
      '差额',
      '本单杂费',
      '收款状态',
      '收款时间',
      '状态'
    ]
    const rows = lineRows.value.map((row) =>
      [
        row.outNo,
        row.customerName,
        row.warehouseCode,
        row.rateName,
        row.outAt,
        measure(row.volumeCbm),
        money(row.systemRent),
        money(row.settleAmount),
        money(row.diff),
        money(row.feeTotal),
        row.settled ? '已收' : '未收',
        shortTime(row.receivedAt),
        row.status === 'void' ? '作废' : '生效'
      ]
        .map(csvCell)
        .join(',')
    )
    const blob = new Blob([`\ufeff${[header.map(csvCell).join(','), ...rows].join('\r\n')}`], {
      type: 'text/csv;charset=utf-8;'
    })
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = `对账单_${month.value}.csv`
    document.body.appendChild(link)
    link.click()
    document.body.removeChild(link)
    URL.revokeObjectURL(url)
    ElMessage.success(`已导出 ${lineRows.value.length} 条出库明细`)
  } catch (e) {
    ElMessage.error(errorMessage(e, '导出失败'))
  } finally {
    exporting.value = false
  }
}

function openBill(row: ReconLine) {
  billMode.value = 'outbound'
  billVisible.value = true
  bill.value = null
  billError.value = ''
  billOutboundId.value = row.outboundId
  billBatchId.value = row.batchId ?? null
  void loadBill()
}

function openBatchBill(row: ReconBatch) {
  billMode.value = 'batch'
  billVisible.value = true
  billBatchId.value = row.batchId
  batchBill.value = null
  batchBillError.value = ''
  void loadBatchBill()
}

function openBatchBillById(batchId: number) {
  billMode.value = 'batch'
  billBatchId.value = batchId
  batchBill.value = null
  batchBillError.value = ''
  void loadBatchBill()
}

/** 打印 / 另存为 PDF：临时隐藏后台页面，只输出当前账单。 */
function printBill() {
  document.body.classList.add('printing-bill')
  const done = () => {
    document.body.classList.remove('printing-bill')
    window.removeEventListener('afterprint', done)
  }
  window.addEventListener('afterprint', done)
  window.print()
}

function openOutboundFromBatch(outboundId: number) {
  billMode.value = 'outbound'
  bill.value = null
  billError.value = ''
  billOutboundId.value = outboundId
  void loadBill()
}

async function loadBatchBill() {
  if (!billBatchId.value) return
  batchBillLoading.value = true
  batchBillError.value = ''
  try {
    batchBill.value = await getBatchBill(billBatchId.value, month.value)
  } catch (e) {
    batchBill.value = null
    batchBillError.value = errorMessage(e, '批次账单加载失败')
  } finally {
    batchBillLoading.value = false
  }
}

async function loadBill() {
  if (!billOutboundId.value) return
  billLoading.value = true
  billError.value = ''
  try {
    bill.value = await getOutboundBill(billOutboundId.value)
  } catch (e) {
    bill.value = null
    billError.value = errorMessage(e, '账单预览加载失败')
  } finally {
    billLoading.value = false
  }
}

function onLineCommand(command: string, row: ReconLine) {
  if (command === 'deal') openDeal(row)
  else if (command === 'receipt') openReceipt(row)
  else if (command === 'undo') undoReceipt(row)
}

function openDeal(row: ReconLine) {
  dealingLine.value = row
  dealForm.amount = row.settleAmount
  dealForm.reason = ''
  dealRequestId.value = newRequestId()
  dealFormRef.value?.clearValidate()
  dealVisible.value = true
}

async function submitDeal() {
  if (!dealFormRef.value || !dealingLine.value) return
  const valid = await dealFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    const line = await setSettleOverride(dealingLine.value.outboundId, {
      amount: dealForm.amount,
      reason: dealForm.reason,
      clientRequestId: dealRequestId.value
    })
    ElMessage.success(
      `结算金额已改为 ${money(line.settleAmount)} 元，重算差额 ${money(line.diff)} 元`
    )
    dealVisible.value = false
    await Promise.all([loadActive(), loadRecon()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '调整失败'))
  } finally {
    submitting.value = false
  }
}

async function restoreSettle() {
  if (!dealingLine.value) return
  submitting.value = true
  try {
    const line = await setSettleOverride(dealingLine.value.outboundId, {
      amount: null,
      clientRequestId: newRequestId()
    })
    ElMessage.success(`已恢复系统仓租 ${money(line.settleAmount)} 元`)
    dealVisible.value = false
    await Promise.all([loadActive(), loadRecon()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '恢复失败'))
  } finally {
    submitting.value = false
  }
}

function openReceipt(row: ReconLine) {
  receiptingLine.value = row
  receiptForm.amount = Math.max(0.01, round2(row.settleAmount - row.receivedAmount))
  receiptRequestId.value = newRequestId()
  receiptFormRef.value?.clearValidate()
  receiptVisible.value = true
}

async function submitReceipt() {
  if (!receiptFormRef.value || !receiptingLine.value) return
  const valid = await receiptFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    const line = await markReceipt(receiptingLine.value.outboundId, {
      amount: receiptForm.amount,
      clientRequestId: receiptRequestId.value
    })
    const outstanding = round2(line.settleAmount - line.receivedAmount)
    ElMessage.success(
      outstanding <= 0
        ? `出库单 ${line.outNo} 已收清`
        : `已收 ${money(receiptForm.amount)} 元，未收 ${money(outstanding)} 元`
    )
    receiptVisible.value = false
    await Promise.all([loadActive(), loadRecon()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '标记收款失败'))
  } finally {
    submitting.value = false
  }
}

async function undoReceipt(row: ReconLine) {
  try {
    await ElMessageBox.confirm(`确认撤销出库单「${row.outNo}」的全部收款记录？`, '撤销收款', {
      type: 'warning',
      confirmButtonText: '确认撤销',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }
  try {
    await reverseReceipt(row.outboundId)
    ElMessage.success('收款已撤销')
    await Promise.all([loadActive(), loadRecon()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '撤销失败'))
  }
}

async function markPaid(row: Fee) {
  const action = row.direction === 'payable' ? '已付' : '已收'
  try {
    await ElMessageBox.confirm(`确认将杂费「${row.feeNo}」整笔标记为${action}？`, `标记${action}`, {
      type: 'warning',
      confirmButtonText: '确认',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }
  try {
    await updateFee(row.id, { paid: true })
    ElMessage.success(`已标记为${action}`)
    await Promise.all([loadFees(), loadRecon(), loadActive()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '标记失败'))
  }
}

function openSettle(row: Fee) {
  settlingFee.value = row
  settleForm.amount = Math.max(0.01, Math.round((row.amount - row.paidAmount) * 100) / 100)
  settleForm.note = ''
  settleRequestId.value = newRequestId()
  settleFormRef.value?.clearValidate()
  settleVisible.value = true
}

async function submitSettle() {
  if (!settleFormRef.value || !settlingFee.value) return
  const valid = await settleFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    const fee = await settleFee(settlingFee.value.id, {
      amount: settleForm.amount,
      note: settleForm.note,
      clientRequestId: settleRequestId.value
    })
    ElMessage.success(
      fee.paid === 1
        ? `杂费 ${fee.feeNo} 已结清`
        : `已核销 ${money(settleForm.amount)} 元，剩余 ${money(fee.amount - fee.paidAmount)} 元`
    )
    settleVisible.value = false
    await Promise.all([loadFees(), loadRecon(), loadActive()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '核销失败'))
  } finally {
    submitting.value = false
  }
}

function openAdjust(row: Fee) {
  adjustingFee.value = row
  adjustForm.amount = row.amount
  adjustForm.reason = ''
  adjustFormRef.value?.clearValidate()
  adjustVisible.value = true
}

async function submitAdjust() {
  if (!adjustFormRef.value || !adjustingFee.value) return
  const valid = await adjustFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    await adjustFee(adjustingFee.value.id, { ...adjustForm })
    ElMessage.success('金额已调整')
    adjustVisible.value = false
    await Promise.all([loadFees(), loadRecon(), loadActive()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '调整失败'))
  } finally {
    submitting.value = false
  }
}

onMounted(() => {
  void loadCustomers()
  void loadRecon()
  void loadActive()
  void loadFees()
})
</script>

<style scoped>
.unpaid-text {
  color: var(--danger);
  font-weight: 600;
}

.diff-down {
  color: var(--brand);
}

.diff-up {
  color: var(--warn);
}

.warn-text {
  color: var(--warn);
}

.line-totals {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 16px;
  padding: 10px 16px;
  border-top: 1px solid var(--line);
  background: var(--bg);
  color: var(--ink-2);
  font-size: 12px;
}

.line-totals b {
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}
</style>
