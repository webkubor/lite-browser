/**
 * extractCode 单元测试（mailcase v0）
 * 职责：验证验证码提取的关键词定位、长度区间与三态口径（null=没提到，不是 0）。
 */

import { describe, expect, test } from 'bun:test'
import { extractCode } from '../src/extract'

describe('extractCode', () => {
  test('中文关键词行取验证码', () => {
    expect(extractCode('您的验证码是 384920，5 分钟内有效。')).toBe('384920')
  })

  test('英文关键词行取验证码', () => {
    expect(extractCode('Your verification code is 847261.')).toBe('847261')
  })

  test('code 整词命中但不误中 encode', () => {
    expect(extractCode('please encode 112233')).toBe('112233') // 无关键词行，退回全文独立数字段
    expect(extractCode('your code is 556677')).toBe('556677')
  })

  test('长度区间过滤', () => {
    expect(extractCode('验证码 2026 年 11 月 19 日 847261')).toBe('847261')
    expect(extractCode('验证码 847261', [6, 6])).toBe('847261')
    expect(extractCode('验证码 123', [6, 6])).toBeNull()
  })

  test('没提到验证码返回 null，不压成 0', () => {
    expect(extractCode('欢迎注册，祝使用愉快。')).toBeNull()
    expect(extractCode('')).toBeNull()
    expect(extractCode('验证码是零')).toBeNull()
  })
})
