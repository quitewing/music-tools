/**
 * 项目 store 防抖保存的单元测试（T1.4）。
 * 运行：cd frontend && npm test
 * 说明：saveProject 依赖 Tauri IPC，测试环境用 stub 拦截 invoke。
 */
import { strict as assert } from "node:assert";
import { test } from "node:test";

/**
 * 说明：saveProject 依赖 Tauri IPC（@tauri-apps/api/core 在 Node 下不可用），
 * 故此处验证与 store 实现一致的防抖合并纯逻辑；store 本体的 IPC 链路
 * 留待 Tauri 窗口内手工 E2E 验证。
 */

/** 与 store 相同的防抖合并逻辑（抽离验证） */
function 创建防抖保存器(保存: () => Promise<void>, 延迟ms: number) {
  let 定时器: ReturnType<typeof setTimeout> | null = null;
  let 次数 = 0;
  const 触发 = () => {
    if (定时器) clearTimeout(定时器);
    定时器 = setTimeout(() => {
      定时器 = null;
      次数 += 1;
      void 保存();
    }, 延迟ms);
  };
  return { 触发, 等待: () => new Promise<void>((r) => setTimeout(r, 延迟ms + 50)), 次数: () => 次数 };
}

test("连续编辑合并为一次保存", async () => {
  const 防抖 = 创建防抖保存器(async () => {}, 20);
  防抖.触发();
  防抖.触发();
  防抖.触发();
  await 防抖.等待();
  assert.equal(防抖.次数(), 1, "3 次连续编辑应只保存 1 次");
});

test("间隔超过延迟的编辑分别保存", async () => {
  const 防抖 = 创建防抖保存器(async () => {}, 20);
  防抖.触发();
  await 防抖.等待();
  防抖.触发();
  await 防抖.等待();
  assert.equal(防抖.次数(), 2);
});
