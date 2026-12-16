<template>
  <div class="login-page">
    <div class="login-card">
      <div class="brand-mark">华荣仓储</div>
      <h1>运营后台</h1>
      <p class="muted">仓库 · 仓租 · 对账一站管理</p>

      <el-alert
        v-if="error"
        :title="error"
        :type="errorTone"
        :closable="false"
        show-icon
        class="login-error"
      />

      <el-form label-position="top" @submit.prevent="onSubmit">
        <el-form-item label="用户名">
          <el-input v-model="username" placeholder="请输入用户名" autocomplete="username" />
        </el-form-item>
        <el-form-item label="密码">
          <el-input
            v-model="password"
            type="password"
            show-password
            placeholder="请输入密码"
            autocomplete="current-password"
          />
        </el-form-item>
        <div class="login-row">
          <el-checkbox v-model="remember">记住登录（7 天）</el-checkbox>
          <button type="button" class="link" @click="forgotVisible = true">忘记密码？</button>
        </div>
        <el-button
          type="primary"
          native-type="submit"
          :loading="loading"
          class="login-submit"
        >
          {{ loading ? '正在验证账号与权限…' : '登录' }}
        </el-button>
      </el-form>
    </div>

    <el-dialog v-model="forgotVisible" title="忘记密码" width="460px">
      <p>请联系管理员在「账号与权限」中重置密码。</p>
      <p class="muted" style="margin-top: 8px">
        邮箱自助找回功能规划中，本版本不发送邮件，也不会向外部服务泄露账号信息。
      </p>
      <template #footer>
        <el-button type="primary" @click="forgotVisible = false">我知道了</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { signIn } from '../stores/auth'
import { ApiError } from '../api/http'

const router = useRouter()
const route = useRoute()

const username = ref('')
const password = ref('')
const remember = ref(false)
const error = ref('')
const errorTone = ref<'error' | 'warning'>('error')
const loading = ref(false)
const forgotVisible = ref(false)

async function onSubmit() {
  if (loading.value) return
  if (!username.value.trim() || !password.value) {
    errorTone.value = 'warning'
    error.value = '请输入用户名和密码'
    return
  }

  loading.value = true
  error.value = ''
  try {
    await signIn(username.value.trim(), password.value, remember.value)
    const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/dashboard'
    await router.replace(redirect)
  } catch (e) {
    const message = e instanceof Error ? e.message : '登录失败，请稍后重试'
    error.value = message
    errorTone.value = e instanceof ApiError && [403, 423].includes(e.status) ? 'warning' : 'error'
  } finally {
    loading.value = false
  }
}
</script>

<style scoped>
.login-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin: -4px 0 14px;
}

.link {
  border: 0;
  background: transparent;
  color: var(--brand);
  font-size: 13px;
  cursor: pointer;
}

.link:hover {
  text-decoration: underline;
}
</style>
