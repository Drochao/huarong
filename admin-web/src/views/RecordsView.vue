<template>
  <div>
    <div class="page-head">
      <div>
        <h1>出入库记录</h1>
        <p class="muted">查询入库批次与出库单，支持改柜号/唛头与带密码确认的作废。</p>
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
      <el-button size="small" plain class="retry-button" @click="reload">重试</el-button>
    </el-alert>

    <el-card shadow="never" class="panel-card">
      <el-tabs v-model="activeTab" @tab-change="onTabChange">
        <el-tab-pane label="入库批次" name="inbound">
          <div class="filters">
            <el-input
              v-model="inboundKeyword"
              placeholder="批次号 / 柜号 / 唛头"
              clearable
              @keyup.enter="onInboundSearch"
              @clear="onInboundSearch"
            />
            <el-select v-model="inboundStatus" placeholder="全部状态" clearable style="width: 140px">
              <el-option label="已确认" value="confirmed" />
              <el-option label="草稿" value="draft" />
              <el-option label="已作废" value="void" />
            </el-select>
            <el-button type="primary" plain @click="onInboundSearch">查询</el-button>
            <span class="spacer" />
            <span class="muted">共 {{ inboundTotal }} 条</span>
          </div>

          <el-table v-loading="inboundLoading" :data="inboundRows" border stripe size="small">
            <el-table-column prop="batchNo" label="批次号" width="170" />
            <el-table-column prop="customerName" label="客户" min-width="120" show-overflow-tooltip />
            <el-table-column prop="productName" label="品名" min-width="110" show-overflow-tooltip />
            <el-table-column label="仓库/库位" width="130">
              <template #default="{ row }">{{ row.warehouseCode }} / {{ row.slotCode }}</template>
            </el-table-column>
            <el-table-column prop="containerNo" label="柜号" min-width="120" show-overflow-tooltip />
            <el-table-column prop="markNo" label="唛头" min-width="110" show-overflow-tooltip />
            <el-table-column label="箱数" width="100" align="right">
              <template #default="{ row }">{{ row.remainingBoxes }} / {{ row.boxes }}</template>
            </el-table-column>
            <el-table-column label="状态" width="90">
              <template #default="{ row }">
                <el-tag :type="batchTag(row.status)" size="small" effect="plain">
                  {{ batchLabel(row.status) }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="inboundAt" label="入库日期" width="115" />
            <el-table-column v-if="canWrite" label="操作" width="130" fixed="right">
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
              <el-empty description="暂无入库批次" />
            </template>
          </el-table>

          <div class="pager">
            <el-pagination
              layout="total, prev, pager, next"
              :total="inboundTotal"
              :current-page="inboundPage"
              :page-size="inboundPageSize"
              @current-change="onInboundPageChange"
            />
          </div>
        </el-tab-pane>

        <el-tab-pane label="出库单" name="outbound">
          <div class="filters">
            <el-date-picker
              v-model="outboundRange"
              type="daterange"
              value-format="YYYY-MM-DD"
              start-placeholder="开始日期"
              end-placeholder="结束日期"
              style="width: 260px"
            />
            <el-button type="primary" plain @click="onOutboundSearch">查询</el-button>
            <el-button @click="onOutboundReset">重置</el-button>
            <span class="spacer" />
            <span class="muted">共 {{ outboundTotal }} 条</span>
          </div>

          <el-table v-loading="outboundLoading" :data="outboundRows" border stripe size="small">
            <el-table-column prop="outNo" label="出库单号" width="170" />
            <el-table-column prop="batchNo" label="批次号" width="170" />
            <el-table-column prop="customerName" label="客户" min-width="120" show-overflow-tooltip />
            <el-table-column prop="productName" label="品名" min-width="110" show-overflow-tooltip />
            <el-table-column label="箱数" width="80" align="right">
              <template #default="{ row }">{{ row.boxes }}</template>
            </el-table-column>
            <el-table-column label="体积" width="100" align="right">
              <template #default="{ row }">{{ measure(row.volumeCbm) }}</template>
            </el-table-column>
            <el-table-column label="天数/计费" width="105" align="right">
              <template #default="{ row }">{{ row.days }} / {{ row.chargeDays }}</template>
            </el-table-column>
            <el-table-column label="仓租" width="110" align="right">
              <template #default="{ row }">{{ money(row.rent) }}</template>
            </el-table-column>
            <el-table-column label="状态" width="90">
              <template #default="{ row }">
                <el-tag :type="row.status === 'confirmed' ? 'success' : 'danger'" size="small" effect="plain">
                  {{ row.status === 'confirmed' ? '已确认' : '已作废' }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="outAt" label="出库日期" width="115" />
            <el-table-column v-if="canWrite" label="操作" width="90" fixed="right">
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
              <el-empty description="暂无出库单" />
            </template>
          </el-table>

          <div class="pager">
            <el-pagination
              layout="total, prev, pager, next"
              :total="outboundTotal"
              :current-page="outboundPage"
              :page-size="outboundPageSize"
              @current-change="onOutboundPageChange"
            />
          </div>
        </el-tab-pane>
      </el-tabs>
    </el-card>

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
  updateBatch,
  voidBatch,
  voidOutbound,
  type Batch,
  type Outbound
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
const inboundLoading = ref(false)

const outboundRows = ref<Outbound[]>([])
const outboundTotal = ref(0)
const outboundPage = ref(1)
const outboundPageSize = ref(10)
const outboundRange = ref<[string, string] | null>(null)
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
      to: outboundRange.value?.[1]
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

onMounted(loadInbound)
</script>
