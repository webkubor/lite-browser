/**
 * mailcase 命令行入口
 * 职责：latest / watch 两个子命令，从 Mailpit 收件箱取邮件、提取验证码。
 * 用法：bun src/cli.ts latest <addr> | bun src/cli.ts watch <addr>
 */

import { MailpitProvider } from './providers/mailpit'

/** 打印用法并退出 */
function usage(): never {
  console.error('用法: mailcase latest <addr> | mailcase watch <addr>')
  process.exit(2)
}

const [command, address] = process.argv.slice(2)
if (!command || !address) usage()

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
