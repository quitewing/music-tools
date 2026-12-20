/** 错误文案映射测试（node:test）：枚举全覆盖 + 兜底行为。 */
import assert from "node:assert/strict";
import { test } from "node:test";

import { ErrorCodes } from "../api/bridge";
import { 全部错误码, 错误标题, 错误建议 } from "./错误文案";

test("全部错误码覆盖 Rust 侧枚举与 llm_unavailable", () => {
  // 按字典序排序后比对（_ 的码位大于字母，llm_unavailable 排在 unknown 之后）
  assert.deepEqual([...全部错误码].sort(), [
    ErrorCodes.Audio,
    ErrorCodes.Cancelled,
    ErrorCodes.Config,
    ErrorCodes.Export,
    ErrorCodes.Io,
    ErrorCodes.Llm,
    "llm_unavailable",
    ErrorCodes.Unknown,
  ]);
});

test("每个错误码都有中文标题（非空、不含裸英文码回显）", () => {
  for (const 码 of 全部错误码) {
    const 标题 = 错误标题(码);
    assert.ok(标题.length > 0, `${码} 应有中文标题`);
    assert.notEqual(标题, 码, `${码} 标题不应回显英文码本身`);
    assert.match(标题, /[\u4e00-\u9fa5]/, `${码} 标题应为中文`);
  }
});

test("关键错误码带降级建议操作", () => {
  for (const 码 of [ErrorCodes.Audio, ErrorCodes.Llm, ErrorCodes.Io, "llm_unavailable"]) {
    assert.ok(错误建议(码), `${码} 应有建议操作`);
  }
  // cancelled 无需建议
  assert.equal(错误建议(ErrorCodes.Cancelled), undefined);
});

test("未知错误码回退到「未知错误」标题", () => {
  assert.equal(错误标题("not_a_real_code"), 错误标题(ErrorCodes.Unknown));
  assert.equal(错误建议("not_a_real_code"), undefined);
});
