/**
 * 强密码生成：供账号管理表单的「随机生成」按钮使用。
 *
 * 规则与服务端一致之外再加严：服务端只校验 8-128 位，这里固定 16 位，
 * 且必含大写、小写、数字、符号；字符集剔除 0/O、1/l/I 等易混淆字符，
 * 便于口头转述和手工输入。
 */
const UPPER = 'ABCDEFGHJKLMNPQRSTUVWXYZ'
const LOWER = 'abcdefghijkmnpqrstuvwxyz'
const DIGITS = '23456789'
const SYMBOLS = '!@#$%^&*()-_=+'

const PASSWORD_LENGTH = 16
const POOLS = [UPPER, LOWER, DIGITS, SYMBOLS]
const ALL = POOLS.join('')

/** 无偏随机整数：拒绝采样丢掉末尾不完整区间，避免取模偏差。 */
function randomInt(max: number): number {
  const limit = Math.floor(0x1_0000_0000 / max) * max
  const buffer = new Uint32Array(1)
  do {
    crypto.getRandomValues(buffer)
  } while (buffer[0] >= limit)
  return buffer[0] % max
}

function pick(source: string): string {
  return source[randomInt(source.length)]
}

export function generateStrongPassword(length = PASSWORD_LENGTH): string {
  const chars = POOLS.map(pick)
  while (chars.length < length) chars.push(pick(ALL))
  // 洗牌，避免前四位固定为「大写、小写、数字、符号」的顺序。
  for (let i = chars.length - 1; i > 0; i -= 1) {
    const j = randomInt(i + 1)
    ;[chars[i], chars[j]] = [chars[j], chars[i]]
  }
  return chars.join('')
}

/** 复制到剪贴板；非安全上下文（http）下回退到 execCommand。 */
export async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text)
      return true
    }
  } catch {
    // 权限被拒或非安全上下文，走下面的回退方案。
  }
  try {
    const area = document.createElement('textarea')
    area.value = text
    area.setAttribute('readonly', '')
    area.style.position = 'fixed'
    area.style.top = '-1000px'
    area.style.opacity = '0'
    document.body.appendChild(area)
    area.select()
    const copied = document.execCommand('copy')
    area.remove()
    return copied
  } catch {
    return false
  }
}
