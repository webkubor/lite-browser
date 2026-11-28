/**
 * mailcase 模块入口
 * 职责：导出 Mailpit/IMAP 收件箱 provider 与验证码提取器，供浏览器应用和测试复用。
 */

export { MailpitProvider } from './providers/mailpit'
export { ImapProvider, presetFor, toMailMessage } from './providers/imap'
export { extractCode } from './extract'
export type { ImapAccount } from './providers/imap'
export type { MailMessage, MailboxProvider, WaitForCodeOptions } from './types'
