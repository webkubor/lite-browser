/**
 * Mailpit 驱动映射函数测试（mailcase v0）
 * 职责：验证 parseSearch / parseDetail 对真实 Mailpit 响应形状的映射（纯函数，不复刻实现）。
 */

import { describe, expect, test } from 'bun:test'
import { parseDetail, parseSearch } from '../src/providers/mailpit'

describe('parseSearch', () => {
  test('映射 Mailpit 搜索响应', () => {
    const messages = parseSearch({
      total: 1,
      messages: [
        {
          ID: 'abc123',
          From: { Address: '{{HOSTNAME_z26cs19x}}' },
          To: [{ Address: 'case-1@mailcase.local' }],
          Subject: '请验证邮箱',
          Created: '{{TIME_n09c23el}}',
        },
      ],
    })
    expect(messages).toHaveLength(1)
    expect(messages[0]!.id).toBe('abc123')
    expect(messages[0]!.from).toBe('{{HOSTNAME_z26cs19x}}')
    expect(messages[0]!.to).toEqual(['case-1@mailcase.local'])
    expect(messages[0]!.subject).toBe('请验证邮箱')
    expect(messages[0]!.text).toBe('')
  })

  test('空响应与形状异常返回空列表', () => {
    expect(parseSearch({})).toEqual([])
    expect(parseSearch({ messages: 'oops' })).toEqual([])
    expect(parseSearch(null)).toEqual([])
  })
})

describe('parseDetail', () => {
  test('取纯文本正文', () => {
    expect(parseDetail({ Text: '验证码 384920' })).toBe('验证码 384920')
    expect(parseDetail({})).toBe('')
    expect(parseDetail(null)).toBe('')
  })
})
