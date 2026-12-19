/**
 * 时间格式化单元测试（T1.3）。
 * 运行方式：npx tsx --test frontend/src/utils/时间.test.ts
 */
import { strict as assert } from "node:assert";
import { test } from "node:test";

import { 格式化分秒, 格式化时长 } from "./时间";

test("格式化分秒：常规与补零", () => {
  assert.equal(格式化分秒(0), "0:00");
  assert.equal(格式化分秒(33), "0:33");
  assert.equal(格式化分秒(253), "4:13");
  assert.equal(格式化分秒(281), "4:41");
  assert.equal(格式化分秒(60), "1:00");
  assert.equal(格式化分秒(3599), "59:59");
});

test("格式化分秒：四舍五入与负数/NaN 归零", () => {
  assert.equal(格式化分秒(59.6), "1:00");
  assert.equal(格式化分秒(-5), "0:00");
  assert.equal(格式化分秒(Number.NaN), "0:00");
});

test("格式化时长：跨小时", () => {
  assert.equal(格式化时长(3600), "1:00:00");
  // 不足一小时退化为 m:ss
  assert.equal(格式化时长(3260), "54:20");
  assert.equal(格式化时长(2726), "45:26");
  assert.equal(格式化时长(7322), "2:02:02");
});

test("格式化时长：不足一小时退化为分秒", () => {
  assert.equal(格式化时长(599), "9:59");
  assert.equal(格式化时长(33), "0:33");
});

test("格式化时长：负数/NaN 归零", () => {
  assert.equal(格式化时长(-1), "0:00");
  assert.equal(格式化时长(Number.NaN), "0:00");
});
