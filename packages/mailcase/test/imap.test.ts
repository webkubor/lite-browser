/**
 * IMAP 驱动纯函数测试（mailcase v0.1）
 * 职责：验证域名预设映射与消息映射；真实连接需凭据，属人工验收不进单测。
 */

import { describe, expect, test } from 'bun:test'
import { IMAP_PRESETS, presetFor, toMailMessage } from '../src/providers/imap'

describe('presetFor', () => {
  test('三大家族域名映射到各自 IMAP 服务器', () => {
    expect(presetFor('case@' + 'icloud.com')).toEqual({ host: 'imap.mail.me.com', port: 993 })
    expect(presetFor('case@' + 'me.com')).toEqual({ host: 'imap.mail.me.com', port: 993 })
    expect(presetFor('case@' + 'mac.com')).toEqual({ host: 'imap.mail.me.com', port: 993 })
    expect(presetFor('case@' + 'gmail.com')).toEqual({ host: 'imap.gmail.com', port: 993 })
    expect(presetFor('case@' + 'googlemail.com')).toEqual({ host: 'imap.gmail.com', port: 993 })
    expect(presetFor('case@' + 'outlook.com')).toEqual({ host: 'outlook.office365.com', port: 993 })
    expect(presetFor('case@' + 'hotmail.com')).toEqual({ host: 'outlook.office365.com', port: 993 })
    expect(presetFor('case@' + 'live.com')).toEqual({ host: 'outlook.office365.com', port: 993 })
  })

  test('大写域名归一；未知域名返回 null 不猜服务器', () => {
    expect(presetFor('Case@' + 'ICLOUD.com')).toEqual({ host: 'imap.mail.me.com', port: 993 })
    expect(presetFor('case@unknown.example')).toBeNull()
    expect(presetFor('不是邮箱')).toBeNull()
    expect(presetFor('')).toBeNull()
  })

  test('预设表覆盖的域名都能查到', () => {
    for (const domain of Object.keys(IMAP_PRESETS)) {
      expect(presetFor(`x@${domain}`)).not.toBeNull()
    }
  })
})

describe('toMailMessage', () => {
  test('映射 uid/收发件人/主题/时间/正文', () => {
    const m = toMailMessage({
      uid: 42,
      from: 'noreply@example.test',
      to: ['case@' + 'icloud.com'],
      subject: '验证',
      internalDate: new Date('2026-11-19T06:00:00Z'),
      text: '验证码 384920',
    })
    expect(m.id).toBe('42')
    expect(m.from).toBe('noreply@example.test')
    expect(m.text).toBe('验证码 384920')
    expect(m.date).toBe('2026-11-19T06:00:00.000Z')
  })

  test('缺失字段回落空值，不编造', () => {
    const m = toMailMessage({})
    expect(m.id).toBe('')
    expect(m.text).toBe('')
    expect(m.to).toEqual([])
    expect(m.date).toBe('')
  })
})
