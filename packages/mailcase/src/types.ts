/**
 * 邮箱领域类型（mailcase v0）
 * 职责：定义收件箱 provider 抽象与邮件消息结构，所有驱动共享一份契约。
 */

/** 一封邮件的可读摘要；正文按需由驱动单独取（列表接口往往不带正文） */
export interface MailMessage {
  /** 驱动内的唯一消息 ID */
  id: string
  /** 发件人地址 */
  from: string
  /** 收件人地址列表 */
  to: string[]
  /** 主题 */
  subject: string
  /** 到达时间（ISO 8601） */
  date: string
  /** 纯文本正文；列表阶段可为空串，取详情后填充 */
  text: string
}

/** waitForCode 的等待参数 */
export interface WaitForCodeOptions {
  /** 总超时毫秒，默认 120_000 */
  timeoutMs?: number
  /** 轮询间隔毫秒，默认 2_000 */
  pollIntervalMs?: number
  /** 验证码长度区间，默认 [4, 8] */
  codeLength?: readonly [number, number]
}

/** 收件箱驱动契约：分配地址、列消息、阻塞等验证码 */
export interface MailboxProvider {
  /** 驱动名（如 mailpit） */
  readonly name: string
  /** 为一个测试用例分配一个收件地址 */
  createAddress(label?: string): string
  /** 列出该地址收到的消息（按时间倒序，正文可为空） */
  listMessages(address: string, opts?: { limit?: number }): Promise<MailMessage[]>
  /** 轮询等待并提取验证码；超时抛错（不返回空值，失败要响） */
  waitForCode(address: string, opts?: WaitForCodeOptions): Promise<string>
}
