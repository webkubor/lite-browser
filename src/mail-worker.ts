/**
 * 真实邮箱 IMAP 适配器
 * 职责：由 Rust 主服务按需启动，复用 mailcase 读取已授权邮箱的邮件。
 */

import { ImapProvider } from '../packages/mailcase/src/providers/imap.ts'

interface Request {
  address: string
  limit?: number
}

for await (const line of consoleInput()) {
  try {
    const request = JSON.parse(line) as Request
    const password = process.env.MAILCASE_IMAP_PASSWORD
    if (!password) throw new Error('MAILCASE_IMAP_PASSWORD is not configured.')
    const provider = new ImapProvider({ address: request.address, appPassword: password })
    const messages = await provider.listMessages(request.address, { limit: request.limit ?? 20 })
    process.stdout.write(`${JSON.stringify({ messages })}\n`)
  } catch (error) {
    process.stdout.write(`${JSON.stringify({ error: error instanceof Error ? error.message : String(error) })}\n`)
  }
}

async function* consoleInput(): AsyncGenerator<string> {
  const decoder = new TextDecoder()
  let buffer = ''
  for await (const chunk of Bun.stdin.stream()) {
    buffer += decoder.decode(chunk, { stream: true })
    const lines = buffer.split('\n')
    buffer = lines.pop() ?? ''
    for (const line of lines) if (line.trim()) yield line
  }
  if (buffer.trim()) yield buffer
}
