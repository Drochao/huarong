import { reactive } from 'vue'
import * as authApi from '../api/auth'
import type { User } from '../api/auth'

export const authState = reactive<{
  user: User | null
  loading: boolean
}>({
  user: null,
  loading: false
})

export async function loadMe(): Promise<User> {
  const result = await authApi.me()
  authState.user = result.user
  return result.user
}

export function hasPermission(permission: string): boolean {
  return authState.user?.permissions?.includes(permission) ?? false
}

export async function signIn(username: string, password: string, remember: boolean): Promise<User> {
  const result = await authApi.login(username, password, remember)
  authState.user = result.user
  return result.user
}

export async function signOut(): Promise<void> {
  authState.loading = true
  try {
    await authApi.logout()
  } finally {
    authState.user = null
    authState.loading = false
  }
}
