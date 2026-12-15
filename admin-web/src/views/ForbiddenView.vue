<template>
  <div class="forbidden-page">
    <el-card shadow="never" class="forbidden-card">
      <el-result icon="warning" title="403" sub-title="无权限访问该页面">
        <template #extra>
          <el-button type="primary" @click="goDashboard">返回看板</el-button>
        </template>
      </el-result>
      <p class="muted forbidden-note">
        <template v-if="authState.user">
          当前账号「{{ authState.user.displayName }}」（{{ roleLabel }}）没有访问
          <code>{{ deniedPath }}</code> 的权限，如需开通请联系管理员。
        </template>
        <template v-else>请先登录后再访问该页面。</template>
      </p>
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { authState } from '../stores/auth'

const route = useRoute()
const router = useRouter()

const roleLabel = computed(() => {
  switch (authState.user?.role) {
    case 'admin':
      return '管理员'
    case 'clerk':
      return '文员'
    default:
      return '未知角色'
  }
})

const deniedPath = computed(() =>
  typeof route.query.from === 'string' ? route.query.from : '/dashboard'
)

function goDashboard() {
  router.replace('/dashboard')
}
</script>
