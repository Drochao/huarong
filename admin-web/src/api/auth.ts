import { api } from './http'

export type Role = 'admin' | 'clerk'

export interface User {
  id: number
  username: string
  displayName: string
  role: Role
  permissions: string[]
}

export interface LoginResult {
  user: User
  csrfToken: string
}

export function login(username: string, password: string, remember: boolean): Promise<LoginResult> {
  return api<LoginResult>('/api/v1/auth/login', {
    method: 'POST',
    body: JSON.stringify({ username, password, remember })
  })
}

export function me(): Promise<{ user: User }> {
  return api<{ user: User }>('/api/v1/auth/me')
}

export function logout(): Promise<{ ok: boolean }> {
  return api<{ ok: boolean }>('/api/v1/auth/logout', { method: 'POST' })
}
