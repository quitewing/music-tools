/**
 * LLM 曲目建议纯逻辑测试（T2.4）：JSON 解析（合法/围栏/非法）、建议转换、勾选收集。
 * 运行：npm test（node:test + tsx）
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  解析建议json,
  推断响应转建议,
  清理响应转建议,
  收集勾选项,
} from "./llm建议";

/* ---------- JSON 解析 ---------- */

test("解析建议json：合法 JSON 数组", () => {
  assert.deepEqual(解析建议json('["甲", "乙"]'), ["甲", "乙"]);
});

test("解析建议json：markdown 围栏包裹", () => {
  assert.deepEqual(解析建议json('```json\n["甲", "乙"]\n```'), ["甲", "乙"]);
  assert.deepEqual(解析建议json('```\n{"titles": ["甲"]}\n```'), { titles: ["甲"] });
});

test("解析建议json：前后夹杂说明文字", () => {
  assert.deepEqual(解析建议json('好的，这是结果：["甲", "乙"] 希望有帮助'), ["甲", "乙"]);
  assert.deepEqual(解析建议json('推断如下\n{"titles": ["甲"]}\n以上'), { titles: ["甲"] });
});

test("解析建议json：非法内容返回 null", () => {
  assert.equal(解析建议json("完全不是 JSON"), null);
  assert.equal(解析建议json('{"titles": [残缺'), null);
  assert.equal(解析建议json(""), null);
});

test("解析建议json：字符串内的括号不干扰平衡", () => {
  assert.deepEqual(解析建议json('["含 [括号] 与 {\\"引号\\""]'), ['含 [括号] 与 {"引号"']);
});

/* ---------- 推断响应 → 建议条目 ---------- */

test("推断响应转建议：10 曲名逐条生成且默认勾选", () => {
  const 响应 = JSON.stringify(["歌1", "歌2", "歌3", "歌4", "歌5", "歌6", "歌7", "歌8", "歌9", "歌10"]);
  const 结果 = 推断响应转建议(响应, 10);
  assert.ok("条目" in 结果);
  if (!("条目" in 结果)) return;
  assert.equal(结果.条目.length, 10);
  assert.equal(结果.条目[0].建议, "歌1");
  assert.ok(结果.条目.every((项) => 项.勾选));
});

test("推断响应转建议：空名称不勾选", () => {
  const 结果 = 推断响应转建议('["歌1", "", "歌3"]', 3);
  assert.ok("条目" in 结果);
  if (!("条目" in 结果)) return;
  assert.equal(结果.条目[1].勾选, false);
  assert.equal(结果.条目[0].勾选, true);
});

test("推断响应转建议：非法 JSON 返回错误", () => {
  const 结果 = 推断响应转建议("不是 JSON", 3);
  assert.ok("错误" in 结果);
});

test("推断响应转建议：数量不一致仍返回条目（用户逐条取舍）", () => {
  const 结果 = 推断响应转建议('["歌1", "歌2"]', 10);
  assert.ok("条目" in 结果);
  if (!("条目" in 结果)) return;
  assert.equal(结果.条目.length, 2);
});

/* ---------- 清理响应 → 建议条目 ---------- */

test("清理响应转建议：与原曲名一一对应，变化项默认勾选", () => {
  const 原名 = [
    { id: "t1", title: "今天的我 [80wusun.com]" },
    { id: "t2", title: "耶利亚女郎" },
  ];
  const 结果 = 清理响应转建议('{"titles": ["今天的我", "耶利亚女郎"]}', 原名);
  assert.ok("条目" in 结果);
  if (!("条目" in 结果)) return;
  assert.equal(结果.条目.length, 2);
  assert.equal(结果.条目[0].勾选, true, "有变化的条目应默认勾选");
  assert.equal(结果.条目[0].建议, "今天的我");
  assert.equal(结果.条目[1].勾选, false, "无变化的条目不勾选");
});

test("清理响应转建议：缺少 titles 返回错误", () => {
  const 结果 = 清理响应转建议('{"foo": []}', [{ id: "t1", title: "甲" }]);
  assert.ok("错误" in 结果);
});

/* ---------- 勾选收集 ---------- */

test("收集勾选项：仅勾选且非空的条目入映射", () => {
  const 映射 = 收集勾选项([
    { id: "a", 原文: "旧", 建议: "新", 勾选: true },
    { id: "b", 原文: "旧", 建议: "新", 勾选: false },
    { id: "c", 原文: "", 建议: "  ", 勾选: true },
  ]);
  assert.equal(映射.size, 1);
  assert.equal(映射.get("a"), "新");
});
