/**
 * Mailpit 收件箱驱动（mailcase v0）
 * 职责：对接本地 Mailpit（SMTP 捕手）的 REST API，实现 MailboxProvider。
 * API：GET /api/v1/search?query=to:"<addr>"、GET /api/v1/message/{ID}
 */

import { extractCode } from '../extract'
import type { MailMessage, MailboxProvider, WaitForCodeOptions } from '../types'

/** Mailpit 搜索结果里的单条消息摘要（只取用得到的字段） */
interface MailpitSummary {
  ID: string
  From?: { Address?: string }
  To?: { Address?: string }[]
  Subject?: string
  Created?: string
}

/** 把 Mailpit 搜索响应映射为 MailMessage 列表（纯函数，便于测试） */
export function parseSearch(data: unknown): MailMessage[] {
  const messages = (data as { messages?: unknown })?.messages
  if (!Array.isArray(messages)) return []
  return messages.map((raw) => {
    const m = raw as MailpitSummary
    return {
      id: m.ID ?? '',
      from: m.From?.Address ?? '',
      to: (m.To ?? []).map((r) => r?.Address ?? '').filter(Boolean),
      subject: m.Subject ?? '',
      date: m.Created ?? '',
      text: '',
    }
  })
}

/** 从 Mailpit 消息详情响应取纯文本正文（纯函数，便于测试） */
export function parseDetail(data: unknown): string {
  return (data as { Text?: string })?.Text ?? ''
}

/** Mailpit 驱动：baseUrl 默认本机 :8025，可用 MAILCASE_MAILPIT_URL 覆盖 */
export class MailpitProvider implements MailboxProvider {
  readonly name = 'mailpit'
  private baseUrl: string

  constructor(baseUrl?: string) {
    this.baseUrl = (baseUrl ?? process.env.MAILCASE_MAILPIT_URL ?? 'http://127.0.0.1:8025').replace(/\/$/, '')
  }

  /** Mailpit 对收件地址不设限，给用例编一个可预测地址即可 */
  createAddress(label = 'case'): string {
    const domain = 'mailcase.test'
    return `${label}-${Math.random().toString(36).slice(2, 8)}@${domain}`
  }

  async listMessages(address: string, opts?: { limit?: number }): Promise<MailMessage[]> {
    const query = encodeURIComponent(`to:"${address}"`)
    const res = await fetch(`${this.baseUrl}/api/v1/search?query=${query}&limit=${opts?.limit ?? 10}`)
    if (!res.ok) throw new Error(`mailpit search HTTP ${res.status}`)
    return parseSearch(await res.json())
  }

  async getMessage(id: string): Promise<MailMessage> {
    const res = await fetch(`${this.baseUrl}/api/v1/message/${encodeURIComponent(id)}`)
    if (!res.ok) throw new Error(`mailpit message HTTP ${res.status}`)
    const data = (await res.json()) as { ID?: string; From?: { Address?: string }; To?: { Address?: string }[]; Subject?: string; Date?: string; Text?: string }
    return {
      id: data.ID ?? id,
      from: data.From?.Address ?? '',
      to: (data.To ?? []).map((recipient) => recipient.Address ?? '').filter(Boolean),
      subject: data.Subject ?? '',
      date: data.Date ?? '',
      text: data.Text ?? '',
    }
  }

  /** 轮询等待该地址的验证码；超时抛错并带三态说明 */
  async waitForCode(address: string, opts: WaitForCodeOptions = {}): Promise<string> {
    const timeoutMs = opts.timeoutMs ?? 120_000
    const pollIntervalMs = opts.pollIntervalMs ?? 2_000
    const codeLength = opts.codeLength ?? [4, 8]
    const deadline = Date.now() + timeoutMs

    while (Date.now() < deadline) {
      for (const summary of await this.listMessages(address)) {
        const res = await fetch(`${this.baseUrl}/api/v1/message/${summary.id}`)
        if (!res.ok) continue
        const code = extractCode(parseDetail(await res.json()), codeLength)
        if (code) return code
      }
      await new Promise((r) => setTimeout(r, pollIntervalMs))
    }
    throw new Error(`等待验证码超时（${timeoutMs}ms）：${address} 未收到含验证码的邮件（null=没提到验证码，不是 0）`)
  }
}
