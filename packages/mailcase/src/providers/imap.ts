/**
 * IMAP 收件箱驱动（mailcase v0.1）
 * 职责：对真实邮箱（icloud/gmail/outlook）通过 IMAP 收取验证码。
 * 认证：icloud/gmail 用应用专用密码；outlook 个人版已禁用基础认证，走 XOAUTH2 access token。
 * API：无外部 HTTP；协议见 MailboxProvider（src/types.ts）。
 */

import { ImapFlow } from 'imapflow'
import PostalMime from 'postal-mime'
import { extractCode } from '../extract'
import type { MailMessage, MailboxProvider, WaitForCodeOptions } from '../types'

/** 域名 → IMAP 服务器预设（ssl 隐式 993） */
export const IMAP_PRESETS: Record<string, { host: string; port: number }> = {
  'icloud.com': { host: 'imap.mail.me.com', port: 993 },
  'me.com': { host: 'imap.mail.me.com', port: 993 },
  'mac.com': { host: 'imap.mail.me.com', port: 993 },
  'gmail.com': { host: 'imap.gmail.com', port: 993 },
  'googlemail.com': { host: 'imap.gmail.com', port: 993 },
  'outlook.com': { host: 'outlook.office365.com', port: 993 },
  'hotmail.com': { host: 'outlook.office365.com', port: 993 },
  'live.com': { host: 'outlook.office365.com', port: 993 },
  '163.com': { host: 'imap.163.com', port: 993 },
}

/** 解析邮箱地址对应的 IMAP 预设；未知域名返回 null（不猜服务器） */
export function presetFor(address: string): { host: string; port: number } | null {
  const domain = address.split('@')[1]?.toLowerCase() ?? ''
  return IMAP_PRESETS[domain] ?? null
}

/** 一个已持有凭据的真实邮箱账户 */
export interface ImapAccount {
  /** 完整邮箱地址 */
  address: string
  /** 应用专用密码（icloud/gmail）与 XOAUTH2 token（outlook）二选一 */
  appPassword?: string
  accessToken?: string
  /** 覆盖预设服务器（可选） */
  host?: string
  port?: number
}

/** 把原始解析结果映射为 MailMessage（纯函数，便于测试） */
export function toMailMessage(raw: {
  uid?: number | string
  from?: string
  to?: string[]
  subject?: string
  internalDate?: Date | string
  text?: string
}): MailMessage {
  return {
    id: String(raw.uid ?? ''),
    from: raw.from ?? '',
    to: raw.to ?? [],
    subject: raw.subject ?? '',
    date: raw.internalDate ? new Date(raw.internalDate).toISOString() : '',
    text: raw.text ?? '',
  }
}

/** IMAP 驱动：一个实例绑定一个真实账户；凭据只从构造参数读，绝不落盘、不进日志。 */
export class ImapProvider implements MailboxProvider {
  readonly name = 'imap'
  constructor(private account: ImapAccount) {}

  /** IMAP 无 catch-all：返回绑定的账户地址本身 */
  createAddress(): string {
    return this.account.address
  }

  private async connect(): Promise<ImapFlow> {
    const preset = this.account.host
      ? { host: this.account.host, port: this.account.port ?? 993 }
      : presetFor(this.account.address)
    if (!preset) throw new Error(`未知邮箱域名，无 IMAP 预设: ${this.account.address}`)
    const client = new ImapFlow({
      host: preset.host,
      port: preset.port,
      secure: true,
      logger: false,
      auth:
        this.account.accessToken !== undefined
          ? { user: this.account.address, accessToken: this.account.accessToken }
          : { user: this.account.address, pass: this.account.appPassword ?? '' },
    })
    await client.connect()
    return client
  }

  /** 取 INBOX 内最新 limit 封（新在前）；逐封解析纯文本正文 */
  private async fetchRecent(client: ImapFlow, limit: number): Promise<MailMessage[]> {
    const found = await client.search({ all: true }, { uid: true })
    const uids = Array.isArray(found) ? found : []
    const recent = uids.slice(-limit).reverse()
    const out: MailMessage[] = []
    for (const uid of recent) {
      const msg = await client.fetchOne(String(uid), { uid: true, envelope: true, source: true }, { uid: true })
      if (!msg) continue
      const parsed = await new PostalMime().parse(msg.source ?? new Uint8Array())
      out.push(
        toMailMessage({
          uid: msg.uid,
          from: (msg.envelope?.from?.[0] as { address?: string } | undefined)?.address ?? parsed.from?.address ?? '',
          to: (msg.envelope?.to ?? []).map((a) => a.address ?? '').filter(Boolean),
          subject: msg.envelope?.subject ?? parsed.subject ?? '',
          internalDate: msg.internalDate,
          text: parsed.text ?? '',
        }),
      )
    }
    return out
  }

  async listMessages(_address: string, opts?: { limit?: number }): Promise<MailMessage[]> {
    const client = await this.connect()
    try {
      const lock = await client.getMailboxLock('INBOX')
      try {
        return await this.fetchRecent(client, opts?.limit ?? 10)
      } finally {
        lock.release()
      }
    } finally {
      await client.logout().catch(() => client.close())
    }
  }

  /** 连接一次并轮询（NOOP 保活）直到提取到验证码；超时抛错 */
  async waitForCode(_address: string, opts: WaitForCodeOptions = {}): Promise<string> {
    const timeoutMs = opts.timeoutMs ?? 120_000
    const pollIntervalMs = opts.pollIntervalMs ?? 3_000
    const codeLength = opts.codeLength ?? [4, 8]
    const deadline = Date.now() + timeoutMs
    const client = await this.connect()
    try {
      const lock = await client.getMailboxLock('INBOX')
      try {
        while (Date.now() < deadline) {
          for (const msg of await this.fetchRecent(client, 5)) {
            const code = extractCode(msg.text, codeLength)
            if (code) return code
          }
          await new Promise((r) => setTimeout(r, pollIntervalMs))
          await client.noop()
        }
      } finally {
        lock.release()
      }
    } finally {
      await client.logout().catch(() => client.close())
    }
    throw new Error(`等待验证码超时（${timeoutMs}ms）：${this.account.address} 未收到含验证码的邮件（null=没提到验证码，不是 0）`)
  }
}
