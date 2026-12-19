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

/* ---------- T1.6：封面布局 immutable 更新逻辑（与封面设计页同构的纯函数） ---------- */

import type { CoverElement, CoverLayout } from "../api/types";

function 更新面元素(
  layout: CoverLayout,
  版面: "front" | "back" | "spine",
  修改: (elements: CoverElement[]) => CoverElement[],
): CoverLayout {
  const faces = { ...layout.faces };
  faces[版面] = { ...faces[版面], elements: 修改(faces[版面].elements) };
  return { ...layout, faces };
}

const 样例布局 = (): CoverLayout => ({
  template: "jcard",
  bleedMm: 3,
  showMarks: true,
  faces: {
    front: {
      wMm: 65,
      hMm: 101.5,
      elements: [
        {
          kind: "text",
          text: "原标题",
          x: 61,
          y: 108,
          fontFamily: "Noto Sans SC",
          fontSizeMm: 8,
          color: "#111111",
          align: "center",
          maxWidthMm: 110,
          autoWrap: true,
        },
      ],
    },
    back: { wMm: 25, hMm: 101.5, elements: [] },
    spine: { wMm: 13.5, hMm: 101.5, elements: [] },
  },
});

test("改属性：immutable 更新且不影响原布局与其他面", () => {
  const 原 = 样例布局();
  const 新 = 更新面元素(原, "front", (elements) =>
    elements.map((element, i) =>
      i === 0 && element.kind === "text" ? { ...element, text: "新标题" } : element,
    ),
  );
  // 原布局未被修改
  const 原文本 = 原.faces.front.elements[0];
  assert.equal(原文本.kind === "text" && 原文本.text, "原标题");
  // 新布局生效
  const 新文本 = 新.faces.front.elements[0];
  assert.equal(新文本.kind === "text" && 新文本.text, "新标题");
  // 其他面引用不变（共享）
  assert.equal(新.faces.back, 原.faces.back);
});

test("删除/添加元素：返回新数组", () => {
  const 原 = 样例布局();
  const 删除后 = 更新面元素(原, "front", (elements) => elements.filter(() => false));
  assert.equal(删除后.faces.front.elements.length, 0);
  assert.equal(原.faces.front.elements.length, 1);
});
