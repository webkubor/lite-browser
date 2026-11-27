/**
 * mailcase 命令行入口
 * 职责：latest / watch / imap 三个子命令，收邮件、提取验证码。
 * 用法：mailcase latest <addr> | mailcase watch <addr> | mailcase imap <addr>
 * imap 凭据从环境变量读（MAILCASE_IMAP_PASSWORD / MAILCASE_IMAP_TOKEN），不进 argv、不落盘。
 */

import { MailpitProvider } from './providers/mailpit'
import { ImapProvider } from './providers/imap'

/** 打印用法并退出 */
function usage(): never {
  console.error('用法: mailcase latest <addr> | mailcase watch <addr> | mailcase imap <addr>')
  process.exit(2)
}

const [command, address] = process.argv.slice(2)
if (!command || !address) usage()

if (command === 'imap') {
  const password = process.env.MAILCASE_IMAP_PASSWORD
  const accessToken = process.env.MAILCASE_IMAP_TOKEN
  if (!password && !accessToken) {
    console.error('缺少凭据：设置 MAILCASE_IMAP_PASSWORD（icloud/gmail 应用专用密码）或 MAILCASE_IMAP_TOKEN（outlook XOAUTH2）')
    process.exit(2)
  }
  const provider = new ImapProvider({ address, appPassword: password, accessToken })
  const code = await provider.waitForCode(address)
  console.log(code)
  process.exit(0)
}

const provider = new MailpitProvider()

if (command === 'latest') {
  const messages = await provider.listMessages(address, { limit: 1 })
  if (messages.length === 0) {
    console.log('（空）该地址还没有收到邮件')
    process.exit(1)
  }
  const m = messages[0]
  console.log(`主题: ${m.subject}\n时间: ${m.date}`)
  process.exit(0)
} else if (command === 'watch') {
  const code = await provider.waitForCode(address)
  console.log(code)
  process.exit(0)
} else {
  usage()
}
