<template>
  <div>
    <div class="toolbar">
      <div class="search">
        <el-input v-model="keyword" placeholder="用户名 / 显示名称" clearable />
      </div>
      <el-button @click="load">刷新</el-button>
      <span class="grow" />
      <span class="note">共 {{ filteredRows.length }} 个账号</span>
      <el-button v-if="canWrite" type="primary" @click="openCreate">新建账号</el-button>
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

    <div class="card">
      <div class="card-b flush">
        <div class="table-scroll">
          <el-table v-loading="loading" :data="pagedRows" scrollbar-always-on>
          <el-table-column prop="username" label="用户名" width="170" class-name="mono" />
          <el-table-column prop="displayName" label="姓名" min-width="150" show-overflow-tooltip />
          <el-table-column label="角色" width="190">
            <template #default="{ row }">
              <el-select
                v-if="canWrite && !isSelf(row)"
                :model-value="row.role"
                size="small"
                style="width: 128px"
                @change="(value: string) => changeRole(row, value)"
              >
                <el-option label="管理员" value="admin" />
                <el-option label="文员" value="clerk" />
              </el-select>
              <span v-else class="pill" :class="row.role === 'admin' ? 'ok' : 'info'">
                {{ roleLabel(row.role) }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="状态" width="95">
            <template #default="{ row }">
              <span class="pill" :class="row.status === 'active' ? 'ok' : 'mute'">
                {{ row.status === 'active' ? '启用' : '停用' }}
              </span>
            </template>
          </el-table-column>
          <el-table-column label="创建时间" width="170" class-name="nowrap">
            <template #default="{ row }"><span class="muted">{{ dateTime(row.createdAt) }}</span></template>
          </el-table-column>
          <el-table-column v-if="canWrite" label="操作" width="220" fixed="right">
            <template #default="{ row }">
              <el-button
                link
                :type="row.status === 'active' ? 'danger' : 'success'"
                :disabled="isSelf(row)"
                @click="toggleStatus(row)"
              >
                {{ row.status === 'active' ? '停用' : '启用' }}
              </el-button>
              <el-button link type="primary" @click="openReset(row)">重置密码</el-button>
            </template>
          </el-table-column>
          <template #empty>
            <div class="empty"><b>暂无账号数据</b>调整关键词后再看</div>
          </template>
          </el-table>
        </div>
      </div>

      <div class="pager">
        <el-pagination
          layout="total, prev, pager, next"
          :total="filteredRows.length"
          :current-page="page"
          :page-size="pageSize"
          @current-change="onPageChange"
        />
      </div>
    </div>

    <el-dialog v-model="createVisible" title="新建账号" width="520px" :close-on-click-modal="false">
      <el-form ref="createFormRef" :model="createForm" :rules="createRules" label-width="90px">
        <el-form-item label="用户名" prop="username">
          <el-input v-model="createForm.username" placeholder="字母、数字、下划线，3-32 位" maxlength="32" />
        </el-form-item>
        <el-form-item label="显示名称" prop="displayName">
          <el-input v-model="createForm.displayName" placeholder="如 张三" maxlength="32" />
        </el-form-item>
        <el-form-item label="密码" prop="password">
          <el-input
            v-model="createForm.password"
            type="password"
            show-password
            placeholder="至少 8 位"
            autocomplete="new-password"
          >
            <template #append>
              <el-button @click="fillGeneratedPassword(createForm, createFormRef)">随机生成</el-button>
            </template>
          </el-input>
        </el-form-item>
        <el-form-item label="角色" prop="role">
          <el-select v-model="createForm.role" style="width: 100%">
            <el-option label="管理员（全部权限）" value="admin" />
            <el-option label="文员（业务页面，基础资料只读）" value="clerk" />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="createVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitCreate">保存</el-button>
        </div>
      </template>
    </el-dialog>

    <el-dialog
      v-model="resetVisible"
      :title="`重置密码 · ${resettingAccount?.username ?? ''}`"
      width="460px"
      :close-on-click-modal="false"
    >
      <el-form ref="resetFormRef" :model="resetForm" :rules="resetRules" label-width="80px">
        <el-form-item label="新密码" prop="password">
          <el-input
            v-model="resetForm.password"
            type="password"
            show-password
            placeholder="至少 8 位"
            autocomplete="new-password"
          >
            <template #append>
              <el-button @click="fillGeneratedPassword(resetForm, resetFormRef)">随机生成</el-button>
            </template>
          </el-input>
        </el-form-item>
      </el-form>
      <p class="form-tip">重置后该账号所有登录会话立即失效，需要用新密码重新登录。</p>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="resetVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="submitReset">确认重置</el-button>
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
  createAccount,
  listAccounts,
  resetAccountPassword,
  updateAccount,
  type Account,
  type AccountInput
} from '../api/business'
import { authState, hasPermission } from '../stores/auth'
import { dateTime, errorMessage } from '../utils/format'
import { copyText, generateStrongPassword } from '../utils/password'

const canWrite = computed(() => hasPermission('user:write'))

const rows = ref<Account[]>([])
const keyword = ref('')
const page = ref(1)
const pageSize = ref(10)
const loading = ref(false)
const error = ref('')

const filteredRows = computed(() => {
  const text = keyword.value.trim().toLowerCase()
  if (!text) return rows.value
  return rows.value.filter(
    (row) =>
      row.username.toLowerCase().includes(text) || row.displayName.toLowerCase().includes(text)
  )
})

const pagedRows = computed(() => {
  const start = (page.value - 1) * pageSize.value
  return filteredRows.value.slice(start, start + pageSize.value)
})

const createVisible = ref(false)
const submitting = ref(false)
const createFormRef = ref<FormInstance>()
const createForm = reactive<AccountInput>({
  username: '',
  displayName: '',
  password: '',
  role: 'clerk'
})
const createRules: FormRules = {
  username: [
    { required: true, message: '请输入用户名', trigger: 'blur' },
    {
      pattern: /^[A-Za-z0-9_.-]{3,32}$/,
      message: '只能包含字母、数字、下划线、短横线或点，长度 3-32 位',
      trigger: 'blur'
    }
  ],
  displayName: [{ required: true, message: '请输入显示名称', trigger: 'blur' }],
  password: [
    { required: true, message: '请输入密码', trigger: 'blur' },
    { min: 8, message: '密码至少 8 位', trigger: 'blur' }
  ],
  role: [{ required: true, message: '请选择角色', trigger: 'change' }]
}

const resetVisible = ref(false)
const resettingAccount = ref<Account | null>(null)
const resetFormRef = ref<FormInstance>()
const resetForm = reactive({ password: '' })
const resetRules: FormRules = {
  password: [
    { required: true, message: '请输入新密码', trigger: 'blur' },
    { min: 8, message: '密码至少 8 位', trigger: 'blur' }
  ]
}

function roleLabel(role: string): string {
  return role === 'admin' ? '管理员' : role === 'clerk' ? '文员' : role
}

function isSelf(row: Account): boolean {
  return authState.user?.id === row.id
}

/** 生成 16 位强密码填入表单、复制到剪贴板，并清掉密码项的校验提示。 */
async function fillGeneratedPassword(
  target: { password: string },
  formRef: FormInstance | undefined
) {
  target.password = generateStrongPassword()
  formRef?.validateField('password').catch(() => undefined)
  const copied = await copyText(target.password)
  if (copied) {
    ElMessage.success('已生成并复制')
  } else {
    ElMessage.warning('已生成，但复制失败，请手动复制')
  }
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    rows.value = await listAccounts()
  } catch (e) {
    rows.value = []
    error.value = errorMessage(e, '账号列表加载失败')
    ElMessage.error(error.value)
  } finally {
    loading.value = false
  }
}

function onPageChange(value: number) {
  page.value = value
}

function openCreate() {
  createForm.username = ''
  createForm.displayName = ''
  createForm.password = ''
  createForm.role = 'clerk'
  createFormRef.value?.clearValidate()
  createVisible.value = true
}

async function submitCreate() {
  if (!createFormRef.value) return
  const valid = await createFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    await createAccount({ ...createForm })
    ElMessage.success('账号已创建')
    createVisible.value = false
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '账号创建失败'))
  } finally {
    submitting.value = false
  }
}

async function changeRole(row: Account, role: string) {
  if (role === row.role) return
  try {
    await updateAccount(row.id, { role })
    ElMessage.success('角色已更新')
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '角色更新失败'))
    await load()
  }
}

async function toggleStatus(row: Account) {
  const next = row.status === 'active' ? 'disabled' : 'active'
  try {
    await ElMessageBox.confirm(
      next === 'disabled'
        ? `确认停用账号「${row.username}」？该账号会话将立即失效。`
        : `确认启用账号「${row.username}」？`,
      '状态变更',
      { type: 'warning', confirmButtonText: '确认', cancelButtonText: '取消' }
    )
  } catch {
    return
  }
  try {
    await updateAccount(row.id, { status: next })
    ElMessage.success(next === 'active' ? '账号已启用' : '账号已停用')
    await load()
  } catch (e) {
    ElMessage.error(errorMessage(e, '状态变更失败'))
  }
}

function openReset(row: Account) {
  resettingAccount.value = row
  resetForm.password = ''
  resetFormRef.value?.clearValidate()
  resetVisible.value = true
}

async function submitReset() {
  if (!resetFormRef.value || !resettingAccount.value) return
  const valid = await resetFormRef.value.validate().catch(() => false)
  if (!valid) return
  submitting.value = true
  try {
    await resetAccountPassword(resettingAccount.value.id, resetForm.password)
    ElMessage.success('密码已重置')
    resetVisible.value = false
  } catch (e) {
    ElMessage.error(errorMessage(e, '重置密码失败'))
  } finally {
    submitting.value = false
  }
}

onMounted(load)
</script>
