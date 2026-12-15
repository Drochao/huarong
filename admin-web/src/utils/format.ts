export function money(value: number | null | undefined): string {
  const n = Number(value ?? 0)
  return Number.isFinite(n) ? n.toFixed(2) : '0.00'
}

export function measure(value: number | null | undefined): string {
  const n = Number(value ?? 0)
  return Number.isFinite(n) ? n.toFixed(3) : '0.000'
}

export function usagePercent(used: number, capacity: number): number {
  if (!capacity || capacity <= 0) return 0
  const percent = (used / capacity) * 100
  if (!Number.isFinite(percent)) return 0
  return Math.min(100, Math.max(0, Math.round(percent * 10) / 10))
}

function pad(value: number): string {
  return String(value).padStart(2, '0')
}

export function todayText(): string {
  const now = new Date()
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

export function monthText(): string {
  const now = new Date()
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}`
}

export function monthStartText(): string {
  return `${monthText()}-01`
}

export function errorMessage(error: unknown, fallback = '请求失败，请稍后重试'): string {
  if (error instanceof Error && error.message) return error.message
  return fallback
}

/** 写接口幂等键：同一表单在成功前重复提交复用同一个 id。 */
export function newRequestId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID()
  }
  return `${Date.now()}-${Math.random().toString(16).slice(2)}`
}

export function dateTime(value: string | null | undefined): string {
  if (!value) return '-'
  return value.replace('T', ' ').slice(0, 19)
}
