import assert from "node:assert/strict";
import { test } from "node:test";

import { 格式化文件大小 } from "./文件大小";

test("小于 1KB 显示字节", () => {
  assert.equal(格式化文件大小(0), "0 B");
  assert.equal(格式化文件大小(512), "512 B");
  assert.equal(格式化文件大小(1023), "1023 B");
});

test("KB/MB/GB 换算与精度", () => {
  assert.equal(格式化文件大小(1024), "1.00 KB");
  assert.equal(格式化文件大小(1536), "1.50 KB");
  assert.equal(格式化文件大小(10 * 1024 * 1024), "10.0 MB");
  assert.equal(格式化文件大小(300 * 1024 * 1024), "300 MB");
  assert.equal(格式化文件大小(2 * 1024 * 1024 * 1024), "2.00 GB");
});

test("非法输入回退为破折号", () => {
  assert.equal(格式化文件大小(-1), "—");
  assert.equal(格式化文件大小(NaN), "—");
  assert.equal(格式化文件大小(Infinity), "—");
});
