<template>
  <div>
    <div class="toolbar">
      <div class="seg">
        <button
          type="button"
          :class="{ on: activeTab === 'inbound' }"
          @click="activeTab = 'inbound'; onTabChange()"
        >
          入库批次
        </button>
        <button
          type="button"
          :class="{ on: activeTab === 'outbound' }"
          @click="activeTab = 'outbound'; onTabChange()"
        >
          出库单
        </button>
      </div>

      <template v-if="activeTab === 'inbound'">
        <div class="search">
          <el-input
            v-model="inboundKeyword"
            placeholder="批次号 / 柜号 / 唛头"
            clearable
            @keyup.enter="onInboundSearch"
            @clear="onInboundSearch"
          />
        </div>
        <el-select v-model="inboundStatus" placeholder="全部状态" clearable style="width: 140px">
          <el-option label="已确认" value="confirmed" />
          <el-option label="草稿" value="draft" />
          <el-option label="已作废" value="void" />
        </el-select>
        <el-select v-model="inboundSalespersonId" placeholder="全部业务员" clearable filterable style="width: 150px">
          <el-option v-for="item in salespersons" :key="item.id" :label="item.name" :value="item.id" />
        </el-select>
        <el-button type="primary" plain @click="onInboundSearch">查询</el-button>
        <el-button @click="inboundKeyword = ''; inboundStatus = ''; inboundSalespersonId = undefined; onInboundSearch()">重置</el-button>
      </template>

      <template v-else>
        <div class="search">
          <el-input
            v-model="outboundKeyword"
            placeholder="出库单号 / 批次 / 柜号 / 唛头"
            clearable
            @keyup.enter="onOutboundSearch"
            @clear="onOutboundSearch"
          />
        </div>
        <el-date-picker
          v-model="outboundRange"
          type="daterange"
          value-format="YYYY-MM-DD"
          start-placeholder="开始日期"
          end-placeholder="结束日期"
          style="width: 250px"
        />
        <el-button type="primary" plain @click="onOutboundSearch">查询</el-button>
        <el-button @click="onOutboundReset">重置</el-button>
      </template>

      <span class="grow"></span>
      <span class="note">共 {{ activeTab === 'inbound' ? inboundTotal : outboundTotal }} 条</span>
    </div>

    <el-alert
      v-if="error"
      :title="error"
      type="error"
      :closable="false"
      show-icon
      class="page-alert"
    >
      <el-button size="small" plain class="retry-button" @click="reload">重试</el-button>
    </el-alert>

    <div v-if="activeTab === 'inbound'" class="card">
      <div class="card-h">
        <h2>入库批次</h2>
        <span class="pill info">入库</span>
        <span class="hint">可改柜号 / 唛头，作废需登录密码确认</span>
      </div>
      <div class="card-b flush">
        <div class="table-scroll">
          <el-table v-loading="inboundLoading" :data="inboundRows" size="small" scrollbar-always-on>
            <el-table-column label="批次号" width="150">
              <template #default="{ row }">
                <span class="mono nowrap">{{ row.batchNo }}</span>
              </template>
            </el-table-column>
            <el-table-column prop="customerName" label="客户" min-width="92" show-overflow-tooltip />
            <el-table-column prop="productName" label="品名" min-width="84" show-overflow-tooltip />
            <el-table-column label="仓库/库位" width="106">
              <template #default="{ row }">
                <span class="wh-tag">{{ row.warehouseCode }}</span>
                <span class="mono nowrap">{{ row.slotCode }}</span>
              </template>
            </el-table-column>
            <el-table-column prop="containerNo" label="柜号" min-width="100" class-name="mono nowrap" show-overflow-tooltip />
            <el-table-column prop="markNo" label="唛头" min-width="76" show-overflow-tooltip />
            <el-table-column label="箱数" width="80" align="right" class-name="num">
              <template #default="{ row }">{{ row.remainingBoxes }} / {{ row.boxes }}</template>
            </el-table-column>
            <el-table-column label="状态" width="72">
              <template #default="{ row }">
                <span
                  class="pill"
                  :class="row.status === 'void' ? 'mute' : row.status === 'draft' ? 'wait' : 'ok'"
                >
                  {{ batchLabel(row.status) }}
                </span>
              </template>
            </el-table-column>
            <el-table-column label="入库日期" width="100" class-name="mono nowrap">
              <template #default="{ row }">
                <span class="mono">{{ row.inboundAt }}</span>
              </template>
            </el-table-column>
            <el-table-column v-if="canWrite" label="操作" width="108" fixed="right">
              <template #default="{ row }">
                <el-button link type="primary" :disabled="row.status === 'void'" @click="openEdit(row)">
                  改单
                </el-button>
                <el-button link type="danger" :disabled="row.status === 'void'" @click="openVoid('batch', row)">
                  作废
                </el-button>
              </template>
            </el-table-column>
            <template #empty>
              <div class="empty"><b>暂无入库批次</b>调整筛选条件后查看</div>
            </template>
          </el-table>
        </div>

        <div class="pager">
          <el-pagination
            layout="total, prev, pager, next"
            :total="inboundTotal"
            :current-page="inboundPage"
            :page-size="inboundPageSize"
            @current-change="onInboundPageChange"
          />
        </div>
      </div>
    </div>

    <div v-else class="card">
      <div class="card-h">
        <h2>出库单</h2>
        <span class="pill ok">出库</span>
        <span class="hint">已确认出库单可查看仓租，作废需登录密码确认</span>
      </div>
      <div class="card-b flush">
        <div class="table-scroll">
          <el-table v-loading="outboundLoading" :data="outboundRows" size="small" scrollbar-always-on>
            <el-table-column label="出库单号" width="144" class-name="mono nowrap">
              <template #default="{ row }">
                <span class="mono">{{ row.outNo }}</span>
              </template>
            </el-table-column>
            <el-table-column label="批次号" width="144" class-name="mono nowrap">
              <template #default="{ row }">
                <span class="mono">{{ row.batchNo }}</span>
              </template>
            </el-table-column>
            <el-table-column prop="customerName" label="客户" min-width="88" show-overflow-tooltip />
            <el-table-column prop="productName" label="品名" min-width="80" show-overflow-tooltip />
            <el-table-column label="箱数" width="62" align="right" class-name="num">
              <template #default="{ row }">{{ row.boxes }}</template>
            </el-table-column>
            <el-table-column label="体积" width="72" align="right" class-name="num">
              <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
            </el-table-column>
            <el-table-column label="天数/计费" width="84" align="right" class-name="num">
              <template #default="{ row }">{{ row.days }} / {{ row.chargeDays }}</template>
            </el-table-column>
            <el-table-column label="仓租" width="84" align="right" class-name="num">
              <template #default="{ row }">{{ money(row.rent) }}</template>
            </el-table-column>
            <el-table-column label="状态" width="68">
              <template #default="{ row }">
                <span class="pill" :class="row.status === 'confirmed' ? 'ok' : 'mute'">
                  {{ row.status === 'confirmed' ? '已确认' : '已作废' }}
                </span>
              </template>
            </el-table-column>
            <el-table-column label="出库日期" width="96" class-name="mono nowrap">
              <template #default="{ row }">
                <span class="mono">{{ row.outAt }}</span>
              </template>
            </el-table-column>
            <el-table-column v-if="canWrite" label="操作" width="72" fixed="right">
              <template #default="{ row }">
                <el-button
                  link
                  type="danger"
                  :disabled="row.status === 'void'"
                  @click="openVoid('outbound', row)"
                >
                  作废
                </el-button>
              </template>
            </el-table-column>
            <template #empty>
              <div class="empty"><b>暂无出库单</b>调整日期范围后查看</div>
            </template>
          </el-table>
        </div>

        <div class="pager">
          <el-pagination
            layout="total, prev, pager, next"
            :total="outboundTotal"
            :current-page="outboundPage"
            :page-size="outboundPageSize"
            @current-change="onOutboundPageChange"
          />
        </div>
      </div>
    </div>

    <el-dialog v-model="editVisible" title="改单（柜号 / 唛头）" width="480px" :close-on-click-modal="false">
      <el-form ref="editFormRef" :model="editForm" label-width="70px">
        <el-form-item label="批次号">
          <span class="mono">{{ editingBatch?.batchNo }}</span>
        </el-form-item>
        <el-form-item label="柜号">
          <el-input v-model="editForm.containerNo" placeholder="选填" maxlength="64" />
        </el-form-item>
        <el-form-item label="唛头">
          <el-input v-model="editForm.markNo" placeholder="选填" maxlength="64" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="editVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitEdit">保存</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog v-model="voidVisible" :title="voidTitle" width="460px" :close-on-click-modal="false">
      <el-alert
        type="warning"
        :closable="false"
        show-icon
        title="作废不可撤销，请输入当前登录账号的密码确认。"
        class="page-alert"
      />
      <el-form ref="voidFormRef" :model="voidForm" :rules="voidRules" label-width="70px">
        <el-form-item label="密码" prop="password">
          <el-input
            v-model="voidForm.password"
            type="password"
            show-password
            placeholder="请输入登录密码"
            autocomplete="current-password"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="voidVisible = false">取消</el-button>
          <el-button type="danger" :loading="submitting" @click="submitVoid">确认作废</el-button>
        </div>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import type { FormInstance, FormRules } from 'element-plus'
import {
  listInbound,
  listOutbound,
  listSalespersons,
  updateBatch,
  voidBatch,
  voidOutbound,
  type Batch,
  type Outbound,
  type Salesperson
} from '../api/business'
import { hasPermission } from '../stores/auth'
import { errorMessage, measure, money } from '../utils/format'

const canWrite = computed(() => hasPermission('movement:create'))

const activeTab = ref<'inbound' | 'outbound'>('inbound')
const error = ref('')
const submitting = ref(false)

const inboundRows = ref<Batch[]>([])
const inboundTotal = ref(0)
const inboundPage = ref(1)
const inboundPageSize = ref(10)
const inboundKeyword = ref('')
const inboundStatus = ref('')
const inboundSalespersonId = ref<number | undefined>(undefined)
const inboundLoading = ref(false)
const salespersons = ref<Salesperson[]>([])

const outboundRows = ref<Outbound[]>([])
const outboundTotal = ref(0)
const outboundPage = ref(1)
const outboundPageSize = ref(10)
const outboundRange = ref<[string, string] | null>(null)
const outboundKeyword = ref('')
const outboundLoading = ref(false)

const editVisible = ref(false)
const editingBatch = ref<Batch | null>(null)
const editFormRef = ref<FormInstance>()
const editForm = reactive({ containerNo: '', markNo: '' })

const voidVisible = ref(false)
const voidType = ref<'batch' | 'outbound'>('batch')
const voidingId = ref(0)
const voidLabel = ref('')
const voidFormRef = ref<FormInstance>()
const voidForm = reactive({ password: '' })
const voidRules: FormRules = {
  password: [{ required: true, message: '请输入当前登录密码', trigger: 'blur' }]
}

const voidTitle = computed(() =>
  voidType.value === 'batch' ? `作废入库批次 ${voidLabel.value}` : `作废出库单 ${voidLabel.value}`
)

function batchLabel(status: string): string {
  switch (status) {
    case 'confirmed':
      return '已确认'
    case 'draft':
      return '草稿'
    case 'void':
      return '已作废'
    default:
      return status
  }
}

function batchTag(status: string): 'success' | 'info' | 'danger' {
  switch (status) {
    case 'confirmed':
      return 'success'
    case 'void':
      return 'danger'
    default:
      return 'info'
  }
}

async function loadInbound() {
  inboundLoading.value = true
  error.value = ''
  try {
    const result = await listInbound({
      page: inboundPage.value,
      pageSize: inboundPageSize.value,
      keyword: inboundKeyword.value.trim(),
      salespersonId: inboundSalespersonId.value,
      status: inboundStatus.value || undefined
    })
    inboundRows.value = result.items
    inboundTotal.value = result.total
  } catch (e) {
    inboundRows.value = []
    inboundTotal.value = 0
    error.value = errorMessage(e, '入库批次加载失败')
    ElMessage.error(error.value)
  } finally {
    inboundLoading.value = false
  }
}

async function loadOutbound() {
  outboundLoading.value = true
  error.value = ''
  try {
    const result = await listOutbound({
      page: outboundPage.value,
      pageSize: outboundPageSize.value,
      from: outboundRange.value?.[0],
      to: outboundRange.value?.[1],
      keyword: outboundKeyword.value.trim()
    })
    outboundRows.value = result.items
    outboundTotal.value = result.total
  } catch (e) {
    outboundRows.value = []
    outboundTotal.value = 0
    error.value = errorMessage(e, '出库单加载失败')
    ElMessage.error(error.value)
  } finally {
    outboundLoading.value = false
  }
}

function reload() {
  if (activeTab.value === 'inbound') void loadInbound()
  else void loadOutbound()
}

function onTabChange() {
  reload()
}

function onInboundSearch() {
  inboundPage.value = 1
  void loadInbound()
}

function onInboundPageChange(value: number) {
  inboundPage.value = value
  void loadInbound()
}

function onOutboundSearch() {
  outboundPage.value = 1
  void loadOutbound()
}

function onOutboundReset() {
  outboundRange.value = null
  outboundKeyword.value = ''
  outboundPage.value = 1
  void loadOutbound()
}

function onOutboundPageChange(value: number) {
  outboundPage.value = value
  void loadOutbound()
}

function openEdit(row: Batch) {
  editingBatch.value = row
  editForm.containerNo = row.containerNo
  editForm.markNo = row.markNo
  editVisible.value = true
}

async function submitEdit() {
  if (!editingBatch.value) return
  submitting.value = true
  try {
    await updateBatch(editingBatch.value.id, {
      containerNo: editForm.containerNo,
      markNo: editForm.markNo
    })
    ElMessage.success('批次已更新')
    editVisible.value = false
    await loadInbound()
  } catch (e) {
    ElMessage.error(errorMessage(e, '改单失败'))
  } finally {
    submitting.value = false
  }
}

function openVoid(type: 'batch' | 'outbound', row: Batch | Outbound) {
  voidType.value = type
  voidingId.value = row.id
  voidLabel.value = type === 'batch' ? (row as Batch).batchNo : (row as Outbound).outNo
  voidForm.password = ''
  voidFormRef.value?.clearValidate()
  voidVisible.value = true
}

async function submitVoid() {
  if (!voidFormRef.value) return
  const valid = await voidFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    if (voidType.value === 'batch') {
      await voidBatch(voidingId.value, voidForm.password)
      ElMessage.success('入库批次已作废')
    } else {
      await voidOutbound(voidingId.value, voidForm.password)
      ElMessage.success('出库单已作废')
    }
    voidVisible.value = false
    await reload()
  } catch (e) {
    ElMessage.error(errorMessage(e, '作废失败'))
  } finally {
    submitting.value = false
  }
}

onMounted(() => {
  void loadInbound()
  void listSalespersons({ page: 1, pageSize: 100 })
    .then((result) => {
      salespersons.value = result.items
    })
    .catch(() => {
      salespersons.value = []
    })
})
</script>
