export function money(value: number | null | undefined): string {
  const n = Number(value ?? 0)
  return Number.isFinite(n) ? n.toFixed(2) : '0.00'
}

export function measure(value: number | null | undefined): string {
  const n = Number(value ?? 0)
  return Number.isFinite(n) ? n.toFixed(3) : '0.000'
}

/** 人民币金额大写，用于结算单/账单打印件。 */
export function rmbUpper(value: number | null | undefined): string {
  let n = Math.round(Number(value ?? 0) * 100) / 100
  if (!Number.isFinite(n)) return '零元整'
  const negative = n < 0
  n = Math.abs(n)

  const digits = '零壹贰叁肆伍陆柒捌玖'
  const units = ['', '拾', '佰', '仟']
  const bigUnits = ['', '万', '亿', '兆']

  const intPart = Math.floor(n)
  const cents = Math.round((n - intPart) * 100)

  let intText = ''
  if (intPart === 0) {
    intText = '零'
  } else {
    const groups: number[] = []
    let rest = intPart
    while (rest > 0) {
      groups.unshift(rest % 10000)
      rest = Math.floor(rest / 10000)
    }
    groups.forEach((group, index) => {
      const big = bigUnits[groups.length - 1 - index]
      if (group === 0) {
        if (big && intText && !intText.endsWith('零')) intText += '零'
        return
      }
      let text = ''
      let zero = false
      const str = String(group)
      for (let i = 0; i < str.length; i++) {
        const d = Number(str[i])
        const pos = str.length - 1 - i
        if (d === 0) {
          zero = true
          continue
        }
        if (zero && text) text += '零'
        zero = false
        text += digits[d] + units[pos]
      }
      if (intText && group < 1000 && !intText.endsWith('零')) intText += '零'
      intText += text + big
    })
    if (intText.endsWith('零')) intText = intText.slice(0, -1)
  }

  let text = `${intText}元`
  const jiao = Math.floor(cents / 10)
  const fen = cents % 10
  if (cents === 0) {
    text += '整'
  } else if (!jiao) {
    text += `零${digits[fen]}分`
  } else {
    text += `${digits[jiao]}角`
    text += fen ? `${digits[fen]}分` : '整'
  }
  return (negative ? '负' : '') + text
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
