<template>
  <div>
    <div class="toolbar">
      <el-button type="primary" plain :loading="reconLoading || lineLoading" @click="reloadAll">
        刷新
      </el-button>
      <span class="grow" />
      <span class="note">共 {{ reconRows.length }} 位客户 · 按月结算</span>
      <el-button v-if="canWrite" type="primary" @click="openCreate">代开杂费</el-button>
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
        <div class="lb">出库客户</div>
        <div class="val">{{ reconTotals.customers }}<small>家</small></div>
        <div class="sub">{{ month }} · 按客户汇总</div>
      </div>
      <div class="kpi">
        <div class="lb">系统仓租</div>
        <div class="val">{{ money(reconTotals.outboundRent) }}<small>元</small></div>
        <div class="sub">出库时按计费方案锁定</div>
      </div>
      <div class="kpi">
        <div class="lb">结算金额</div>
        <div class="val">{{ money(reconTotals.total) }}<small>元</small></div>
        <div class="sub">含杂费合计与在库预估</div>
      </div>
      <div class="kpi">
        <div class="lb">未收金额</div>
        <div class="val">{{ money(reconTotals.feeUnpaid) }}<small>元</small></div>
        <div class="sub">{{ reconTotals.feeUnpaid > 0 ? '存在未收杂费，需跟进收款' : '应收杂费已全部结清' }}</div>
      </div>
      <div class="kpi">
        <div class="lb">应付未付</div>
        <div class="val">{{ money(reconTotals.feePayableUnpaid) }}<small>元</small></div>
        <div class="sub">应付供应商 / 外协费用</div>
      </div>
    </div>

    <div class="card">
      <div class="card-h">
        <h2>按客户汇总</h2>
        <span class="hint">{{ month }} · 仓租于出库时锁定，占比按结算金额</span>
      </div>
      <div class="card-b flush">
        <el-table v-loading="reconLoading" :data="reconRows">
          <el-table-column prop="customerName" label="客户" min-width="160" show-overflow-tooltip>
            <template #default="{ row }"><b>{{ row.customerName }}</b></template>
          </el-table-column>
          <el-table-column prop="outboundRent" label="系统仓租" width="130" align="right">
            <template #default="{ row }">{{ money(row.outboundRent) }}</template>
          </el-table-column>
          <el-table-column prop="feeTotal" label="杂费合计" width="120" align="right">
            <template #default="{ row }">{{ money(row.feeTotal) }}</template>
          </el-table-column>
          <el-table-column prop="feeUnpaid" label="应收未收" width="120" align="right">
            <template #default="{ row }">
              <b v-if="row.feeUnpaid > 0" class="unpaid-text">{{ money(row.feeUnpaid) }}</b>
              <span v-else class="muted">已收清</span>
            </template>
          </el-table-column>
          <el-table-column prop="feePayableUnpaid" label="应付未付" width="120" align="right">
            <template #default="{ row }">
              <b v-if="row.feePayableUnpaid > 0" class="unpaid-text">{{ money(row.feePayableUnpaid) }}</b>
              <span v-else class="muted">已付清</span>
            </template>
          </el-table-column>
          <el-table-column prop="pendingRent" label="在库预估" width="120" align="right">
            <template #default="{ row }">{{ money(row.pendingRent) }}</template>
          </el-table-column>
          <el-table-column prop="total" label="结算金额" width="130" align="right">
            <template #default="{ row }"><span class="amount">{{ money(row.total) }}</span></template>
          </el-table-column>
          <el-table-column label="占比" width="170">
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

    <el-alert
      v-if="lineError"
      :title="lineError"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" plain class="retry-button" @click="loadLines">重试</el-button>
    </el-alert>

    <div class="card">
      <div class="card-h">
        <h2>出库明细</h2>
        <span class="hint">系统仓租不可改；一口价调整与收款标记仅办公室可操作</span>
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
            @change="loadLines"
          >
            <el-option
              v-for="item in customers"
              :key="item.id"
              :label="item.name"
              :value="item.id"
            />
          </el-select>
          <span class="grow" />
          <span class="muted">
            {{ lineTotals.count }} 笔 · 已收 {{ money(lineTotals.receivedAmount) }} 元
          </span>
          <el-button plain :loading="exporting" :disabled="lineRows.length === 0" @click="exportLines">
            导出对账单
          </el-button>
        </div>
      </div>
      <div class="card-b flush">
        <div class="table-scroll">
          <el-table v-loading="lineLoading" :data="lineRows" size="small" scrollbar-always-on>
          <el-table-column label="出库单" width="172">
            <template #default="{ row }">
              <span class="mono">{{ row.outNo }}</span>
              <span v-if="row.status === 'void'" class="pill bad" style="margin-left: 6px">作废</span>
            </template>
          </el-table-column>
          <el-table-column prop="customerName" label="客户" min-width="130" show-overflow-tooltip />
          <el-table-column label="仓库" width="86">
            <template #default="{ row }">
              <span class="pill info">{{ row.warehouseCode }}</span>
            </template>
          </el-table-column>
          <el-table-column label="计费方式" min-width="120" show-overflow-tooltip>
            <template #default="{ row }">{{ row.rateName || '—' }}</template>
          </el-table-column>
          <el-table-column prop="outAt" label="出库日期" width="108" class-name="mono nowrap" />
          <el-table-column label="体积" width="90" align="right">
            <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
          </el-table-column>
          <el-table-column label="系统仓租" width="100" align="right">
            <template #default="{ row }">{{ money(row.systemRent) }}</template>
          </el-table-column>
          <el-table-column label="结算金额" width="110" align="right">
            <template #default="{ row }">
              <span class="amount">{{ money(row.settleAmount) }}</span>
              <div v-if="row.overrideAmount !== null" class="muted">一口价</div>
            </template>
          </el-table-column>
          <el-table-column label="差额" width="106" align="right">
            <template #default="{ row }">
              <span v-if="row.diff === 0" class="muted">—</span>
              <span v-else-if="row.diff > 0" class="diff-down">让利 {{ money(row.diff) }}</span>
              <span v-else class="diff-up">加收 {{ money(-row.diff) }}</span>
            </template>
          </el-table-column>
          <el-table-column label="本单杂费" width="106" align="right">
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
          <el-table-column label="收款" width="114">
            <template #default="{ row }">
              <span class="pill" :class="row.settled ? 'ok' : 'wait'">
                {{ row.settled ? '已收' : '未收' }}
              </span>
              <div v-if="row.receivedAt" class="muted">{{ shortTime(row.receivedAt) }}</div>
              <div v-else-if="!row.settled && row.receivedAmount > 0" class="muted">
                已收 {{ money(row.receivedAmount) }}
              </div>
            </template>
          </el-table-column>
          <el-table-column label="操作" width="256" fixed="right">
            <template #default="{ row }">
              <el-button link type="primary" @click="openBill(row)">账单预览</el-button>
              <el-button
                v-if="canWrite"
                link
                type="primary"
                :disabled="row.status === 'void'"
                @click="openOutboundFee(row)"
              >
                ＋杂费
              </el-button>
              <el-button
                v-if="canWrite"
                link
                type="primary"
                :disabled="row.status === 'void'"
                @click="openDeal(row)"
              >
                {{ row.overrideAmount !== null ? '改一口价' : '调整金额' }}
              </el-button>
              <template v-if="canWrite">
                <el-button
                  v-if="!row.settled"
                  link
                  type="success"
                  :disabled="row.status === 'void'"
                  @click="openReceipt(row)"
                >
                  标记已收
                </el-button>
                <el-button
                  v-if="row.receivedAmount > 0"
                  link
                  type="warning"
                  :disabled="row.status === 'void'"
                  @click="undoReceipt(row)"
                >
                  撤销收款
                </el-button>
              </template>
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
      <div v-if="lineRows.length" class="line-totals">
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

    <el-dialog v-model="createVisible" :title="createTitle" width="540px" :close-on-click-modal="false">
      <el-form ref="createFormRef" :model="createForm" :rules="createRules" label-width="90px">
        <el-form-item label="客户" prop="customerId">
          <el-select
            v-model="createForm.customerId"
            placeholder="请选择客户"
            filterable
            :disabled="!!createForm.outboundId"
            style="width: 100%"
          >
            <el-option
              v-for="item in customers"
              :key="item.id"
              :label="`${item.code} · ${item.name}`"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item v-if="createForm.outboundId" label="关联出库单">
          <span class="mono">{{ createOutboundNo }}</span>
          <span class="muted" style="margin-left: 6px">计入本单杂费</span>
        </el-form-item>
        <el-form-item label="类别" prop="category">
          <el-select v-model="createForm.category" style="width: 100%">
            <el-option label="入库杂费" value="in" />
            <el-option label="出库杂费" value="out" />
            <el-option label="其他" value="other" />
          </el-select>
        </el-form-item>
        <el-form-item label="方向" prop="direction">
          <el-radio-group v-model="createForm.direction">
            <el-radio value="receivable">应收（向客户收）</el-radio>
            <el-radio value="payable">应付（付供应商）</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item v-if="createForm.direction === 'payable'" label="供应商">
          <el-input v-model="createForm.supplier" placeholder="请输入供应商名称" maxlength="64" />
        </el-form-item>
        <el-form-item label="费用项目" prop="item">
          <el-input v-model="createForm.item" placeholder="如 装卸费" maxlength="64" />
        </el-form-item>
        <el-form-item label="金额" prop="amount">
          <el-input-number v-model="createForm.amount" :min="0" :precision="2" :step="10" />
        </el-form-item>
        <el-form-item label="费用日期" prop="feeDate">
          <el-date-picker
            v-model="createForm.feeDate"
            type="date"
            value-format="YYYY-MM-DD"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item label="备注">
          <el-input v-model="createForm.note" type="textarea" :rows="2" maxlength="128" show-word-limit />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="createVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitCreate">保存</el-button>
        </div>
      </template>
    </el-dialog>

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
      title="账单预览"
      width="920px"
      top="6vh"
      class="bill-dialog"
      :close-on-click-modal="false"
    >
      <div v-loading="billLoading" class="bill-stage">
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
        </article>

        <div v-else-if="!billLoading && !billError" class="bill-empty">
          <b>暂无账单数据</b>
          <span>该出库单可能已被删除，请刷新后重试</span>
        </div>
      </div>
      <template #footer>
        <div class="dialog-footer">
          <span class="bill-foot-tip">可直接截图发送给客户，金额与明细以本单为准</span>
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
import { computed, onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import type { FormInstance, FormRules } from 'element-plus'
import {
  adjustFee,
  createFee,
  getOutboundBill,
  getReconLines,
  getReconSummary,
  listCustomers,
  listFees,
  markReceipt,
  reverseReceipt,
  setSettleOverride,
  settleFee,
  updateFee,
  type Customer,
  type Fee,
  type FeeInput,
  type OutboundBill,
  type ReconCustomer,
  type ReconLine,
  type ReconLineTotals
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage, measure, money, monthText, newRequestId, rmbUpper, todayText } from '../utils/format'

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

const billVisible = ref(false)
const billLoading = ref(false)
const billError = ref('')
const bill = ref<OutboundBill | null>(null)
const billOutboundId = ref<number | null>(null)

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

const createOutboundNo = ref('')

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

const createVisible = ref(false)
const submitting = ref(false)
const createRequestId = ref(newRequestId())
const createFormRef = ref<FormInstance>()
const createForm = reactive<FeeInput>({
  customerId: 0,
  category: 'other',
  item: '',
  amount: 0,
  direction: 'receivable',
  supplier: '',
  feeDate: todayText(),
  note: '',
  outboundId: null
})
const createTitle = computed(() => (createForm.outboundId ? '新增本单杂费' : '新增杂费'))
const createRules: FormRules = {
  customerId: [{ required: true, message: '请选择客户', trigger: 'change' }],
  category: [{ required: true, message: '请选择类别', trigger: 'change' }],
  item: [{ required: true, message: '请输入费用项目', trigger: 'blur' }],
  amount: [{ required: true, message: '请输入金额', trigger: 'blur' }],
  feeDate: [{ required: true, message: '请选择费用日期', trigger: 'change' }]
}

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
  void Promise.all([loadRecon(), loadLines()])
}

function reloadAll() {
  void Promise.all([loadRecon(), loadLines()])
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
  billVisible.value = true
  bill.value = null
  billError.value = ''
  billOutboundId.value = row.outboundId
  void loadBill()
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
    await Promise.all([loadLines(), loadRecon()])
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
    await Promise.all([loadLines(), loadRecon()])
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
    await Promise.all([loadLines(), loadRecon()])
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
    await Promise.all([loadLines(), loadRecon()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '撤销失败'))
  }
}

function openOutboundFee(row: ReconLine) {
  createForm.customerId = row.customerId
  createForm.category = 'other'
  createForm.item = ''
  createForm.amount = 0
  createForm.direction = 'receivable'
  createForm.supplier = ''
  createForm.feeDate = row.outAt
  createForm.note = ''
  createForm.outboundId = row.outboundId
  createOutboundNo.value = row.outNo
  createRequestId.value = newRequestId()
  createFormRef.value?.clearValidate()
  createVisible.value = true
}

function openCreate() {
  createForm.customerId = customers.value[0]?.id ?? 0
  createForm.category = 'other'
  createForm.item = ''
  createForm.amount = 0
  createForm.direction = 'receivable'
  createForm.supplier = ''
  createForm.feeDate = todayText()
  createForm.note = ''
  createForm.outboundId = null
  createOutboundNo.value = ''
  createRequestId.value = newRequestId()
  createFormRef.value?.clearValidate()
  createVisible.value = true
}

async function submitCreate() {
  if (!createFormRef.value) return
  const valid = await createFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    const fee = await createFee({ ...createForm, clientRequestId: createRequestId.value })
    ElMessage.success(`杂费 ${fee.feeNo} 已创建`)
    createVisible.value = false
    await Promise.all([loadFees(), loadRecon(), loadLines()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '杂费创建失败'))
  } finally {
    submitting.value = false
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
    await Promise.all([loadFees(), loadRecon(), loadLines()])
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
    await Promise.all([loadFees(), loadRecon(), loadLines()])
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
    await Promise.all([loadFees(), loadRecon(), loadLines()])
  } catch (e) {
    ElMessage.error(errorMessage(e, '调整失败'))
  } finally {
    submitting.value = false
  }
}

onMounted(() => {
  void loadCustomers()
  void loadRecon()
  void loadLines()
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
