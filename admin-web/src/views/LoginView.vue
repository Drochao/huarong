<template>
  <div class="login-page">
    <div class="login-card">
      <div class="brand-mark">华荣仓储</div>
      <h1>运营后台</h1>
      <p class="muted">仓库 · 仓租 · 对账一站管理</p>

      <el-alert
        v-if="error"
        :title="error"
        type="error"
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
        <el-button
          type="primary"
          native-type="submit"
          :loading="loading"
          class="login-submit"
        >
          登录
        </el-button>
      </el-form>

      <div class="login-hint">
        演示账号：<code>admin / admin12345</code> · <code>clerk / clerk12345</code>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { signIn } from '../stores/auth'

const router = useRouter()
const route = useRoute()

const username = ref('admin')
const password = ref('admin12345')
const error = ref('')
const loading = ref(false)

async function onSubmit() {
  if (loading.value) return
  if (!username.value.trim() || !password.value) {
    error.value = '请输入用户名和密码'
    return
  }

  loading.value = true
  error.value = ''
  try {
    await signIn(username.value.trim(), password.value)
    const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/dashboard'
    await router.replace(redirect)
  } catch (e) {
    error.value = e instanceof Error ? e.message : '登录失败，请稍后重试'
  } finally {
    loading.value = false
  }
}
</script>
