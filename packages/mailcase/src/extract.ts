/**
 * 验证码提取（mailcase v0）
 * 职责：从邮件正文提取验证码；中文/英文关键词定位，找不到返回 null。
 * 三态口径：null = 正文里没提到验证码，不是「验证码为 0」。
 */

/** 验证码关键词（英文按整词匹配，避免误中 encode/codec 之类） */
const KEYWORD_PATTERNS: RegExp[] = [
  /验证码|校验码|动态码|激活码/,
  /\b(?:verification|security|confirmation|one[- ]?time)\s+code\b/i,
  /\bOTP\b/,
  /\bcode\b/i,
]

/** 在一行文本里找长度在区间内、最长的一段纯数字（并列取先出现的） */
function bestCodeInLine(line: string, [min, max]: readonly [number, number]): string | null {
  let best: string | null = null
  for (const m of line.matchAll(/\d{1,12}/g)) {
    if (m[0].length >= min && m[0].length <= max && (best === null || m[0].length > best.length)) {
      best = m[0]
    }
  }
  return best
}

/** 从正文提取验证码：优先关键词行，其次全文独立数字段；没有则 null */
export function extractCode(
  text: string,
  codeLength: readonly [number, number] = [4, 8],
): string | null {
  const lines = text.split(/\r?\n/)
  for (const line of lines) {
    if (KEYWORD_PATTERNS.some((p) => p.test(line))) {
      const code = bestCodeInLine(line, codeLength)
      if (code) return code
    }
  }
  for (const line of lines) {
    const code = bestCodeInLine(line, codeLength)
    if (code) return code
  }
  return null
}
