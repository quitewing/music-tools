/**
 * LLM 曲目建议纯逻辑（T2.4）：JSON 响应解析（含 markdown 围栏剥离）
 * 与建议条目构造。与 React/Tauri 解耦，便于 node:test 测试。
 */

/** 一条建议（推断或清理），默认勾选。 */
export interface 建议条目 {
  /** 对应歌单曲目 id（清理场景）或序号文本（推断场景） */
  id: string;
  /** 原文本（清理场景为原曲名；推断场景为空） */
  原文: string;
  /** 建议文本 */
  建议: string;
  /** 是否勾选（默认全选） */
  勾选: boolean;
}

/**
 * 剥离 markdown 代码围栏并解析 LLM 的 JSON 响应。
 * 支持：纯 JSON、```json 围栏、``` 围栏、前后夹杂说明文字（取首个 JSON 值）。
 * 解析失败返回 null（调用方展示原始文本供手动复制）。
 */
export function 解析建议json(响应: string): unknown | null {
  let 文本 = 响应.trim();
  // 剥离 markdown 围栏（```json ... ``` 或 ``` ... ```）。
  const 围栏 = 文本.match(/```(?:json)?\s*\n?([\s\S]*?)\n?\s*```/);
  if (围栏) 文本 = 围栏[1].trim();
  // 直接尝试。
  try {
    return JSON.parse(文本);
  } catch {
    /* 继续：从文本中截取首个 JSON 值 */
  }
  // 截取首个 [ 或 { 开始的平衡片段。
  const 起 = 文本.search(/[[{]/);
  if (起 === -1) return null;
  const 开括号 = 文本[起];
  const 闭括号 = 开括号 === "[" ? "]" : "}";
  let 深度 = 0;
  let 在字符串 = false;
  let 转义 = false;
  for (let i = 起; i < 文本.length; i++) {
    const c = 文本[i];
    if (转义) {
      转义 = false;
      continue;
    }
    if (c === "\\") {
      转义 = true;
      continue;
    }
    if (c === '"') {
      在字符串 = !在字符串;
      continue;
    }
    if (在字符串) continue;
    if (c === 开括号) 深度++;
    else if (c === 闭括号) {
      深度--;
      if (深度 === 0) {
        try {
          return JSON.parse(文本.slice(起, i + 1));
        } catch {
          return null;
        }
      }
    }
  }
  return null;
}

/**
 * 把 track-infer 的响应（字符串数组）转为建议条目。
 * 与时间轴解耦：只产出名称，按序号一一对应；空名称保留（用户可忽略）。
 */
export function 推断响应转建议(响应: string, 曲目数: number): { 条目: 建议条目[] } | { 错误: string } {
  const 值 = 解析建议json(响应);
  if (!Array.isArray(值)) {
    return { 错误: "模型返回的内容不是 JSON 数组，无法解析为曲目列表" };
  }
  const 条目: 建议条目[] = 值.map((v, i) => ({
    id: `infer-${i}`,
    原文: "",
    建议: typeof v === "string" ? v : "",
    勾选: typeof v === "string" && v.trim() !== "",
  }));
  if (条目.length !== 曲目数) {
    // 数量不一致仍展示（用户逐条取舍），但提示核对。
    return { 条目 };
  }
  return { 条目 };
}

/**
 * 把 track-clean 的响应（{"titles": [...]}）转为建议条目。
 * 与输入曲名一一对应；建议与原名相同的条目标记为不勾选（无需应用）。
 */
export function 清理响应转建议(
  响应: string,
  原曲名: { id: string; title: string }[],
): { 条目: 建议条目[] } | { 错误: string } {
  const 值 = 解析建议json(响应);
  if (值 === null || typeof 值 !== "object") {
    return { 错误: "模型返回的内容不是 JSON 对象，无法解析为清理结果" };
  }
  const titles = (值 as { titles?: unknown }).titles;
  if (!Array.isArray(titles)) {
    return { 错误: "模型返回的 JSON 缺少 titles 数组" };
  }
  const 条目: 建议条目[] = [];
  for (let i = 0; i < 原曲名.length; i++) {
    const 原 = 原曲名[i];
    const 建议文本 = typeof titles[i] === "string" ? (titles[i] as string) : 原.title;
    条目.push({
      id: 原.id,
      原文: 原.title,
      建议: 建议文本,
      勾选: 建议文本.trim() !== "" && 建议文本 !== 原.title,
    });
  }
  return { 条目 };
}

/** 应用勾选项后的新曲名映射（id → 建议文本）；仅包含勾选且建议非空的条目。 */
export function 收集勾选项(条目: 建议条目[]): Map<string, string> {
  const 映射 = new Map<string, string>();
  for (const 条目项 of 条目) {
    if (条目项.勾选 && 条目项.建议.trim() !== "") {
      映射.set(条目项.id, 条目项.建议);
    }
  }
  return 映射;
}

/* ---------- T2.5 设计建议（A/B 面拆分 + 书脊文案） ---------- */

/** 一条设计建议（弹窗中逐条勾选）。 */
export interface 设计建议条目 {
  id: "sides" | "spine";
  /** 建议标题（弹窗加粗显示） */
  标题: string;
  /** 建议说明（模型返回内容的可读化摘要） */
  说明: string;
  /** 是否勾选（默认勾选） */
  勾选: boolean;
  /** 是否有可应用的变化（无变化时禁用勾选） */
  有变化: boolean;
}

/** sides-split 响应解析结果。 */
export interface 拆分解析结果 {
  /** 曲目 index → "A"/"B" 映射 */
  映射: Map<number, "A" | "B">;
  /** 与当前归属不同的条目数 */
  变化数: number;
  /** 模型未覆盖的曲目数 */
  未覆盖数: number;
}

/**
 * 解析 sides-split 响应（{"sides": {"1": "A", ...}}，键为 1 起始序号字符串）。
 * 容错：非 "A"/"B" 的值与非法键忽略；返回 null 表示无法解析。
 */
export function 解析拆分响应(响应: string): 拆分解析结果 | null {
  const 值 = 解析建议json(响应);
  if (值 === null || typeof 值 !== "object") return null;
  const sides = (值 as { sides?: unknown }).sides;
  if (sides === null || typeof sides !== "object" || Array.isArray(sides)) return null;
  const 映射 = new Map<number, "A" | "B">();
  for (const [键, 值项] of Object.entries(sides as Record<string, unknown>)) {
    const 序号 = Number(键);
    if (!Number.isInteger(序号) || 序号 < 1) continue;
    if (值项 !== "A" && 值项 !== "B") continue;
    映射.set(序号, 值项);
  }
  if (映射.size === 0) return null;
  return { 映射, 变化数: 0, 未覆盖数: 0 };
}

/**
 * 对比拆分建议与当前归属，统计变化数与未覆盖数。
 * `当前归属` 为 index → "A"/"B"（缺省视为 "B" 之外的"未定"，不计变化）。
 */
export function 拆分差异(
  解析: 拆分解析结果,
  曲目: { index: number; side?: "A" | "B" }[],
): { 变化数: number; 未覆盖数: number } {
  let 变化数 = 0;
  let 未覆盖数 = 0;
  for (const 曲目项 of 曲目) {
    const 建议 = 解析.映射.get(曲目项.index);
    if (建议 === undefined) {
      未覆盖数++;
      continue;
    }
    if (曲目项.side !== undefined && 曲目项.side !== 建议) 变化数++;
  }
  return { 变化数, 未覆盖数 };
}

/** 解析 cover-advise 响应（{"spineText": "..."}）；失败返回 null。 */
export function 解析书脊响应(响应: string): string | null {
  const 值 = 解析建议json(响应);
  if (值 === null || typeof 值 !== "object") return null;
  const text = (值 as { spineText?: unknown }).spineText;
  if (typeof text !== "string" || text.trim() === "") return null;
  return text.trim();
}

/**
 * 把模型响应转为设计建议条目列表。
 * - sides 解析成功且有变化 → 一条默认勾选的建议；
 * - spineText 非空且与当前书脊文案不同 → 一条默认勾选的建议；
 * - 两者都无 → 返回空数组（调用方提示"模型未给出可用建议"）。
 */
export function 设计响应转条目(
  响应: string,
  当前: {
    曲目: { index: number; title: string; side?: "A" | "B" }[];
    当前书脊文案: string;
  },
): { 条目: 设计建议条目[] } | { 错误: string } {
  const 条目: 设计建议条目[] = [];
  const 拆分 = 解析拆分响应(响应);
  if (拆分) {
    const { 变化数, 未覆盖数 } = 拆分差异(拆分, 当前.曲目);
    if (变化数 > 0) {
      const a数 = [...拆分.映射.values()].filter((s) => s === "A").length;
      const b数 = [...拆分.映射.values()].filter((s) => s === "B").length;
      条目.push({
        id: "sides",
        标题: "A/B 面拆分",
        说明: `建议拆分为 A 面 ${a数} 首 + B 面 ${b数} 首（与当前归属有 ${变化数} 处不同${未覆盖数 > 0 ? `；${未覆盖数} 首未覆盖，保留原归属` : ""}）`,
        勾选: true,
        有变化: true,
      });
    }
  }
  const 书脊 = 解析书脊响应(响应);
  if (书脊 && 书脊 !== 当前.当前书脊文案) {
    条目.push({
      id: "spine",
      标题: "书脊文案",
      说明: `竖排「${书脊}」（当前：${当前.当前书脊文案 || "（空）"}）`,
      勾选: true,
      有变化: true,
    });
  }
  if (条目.length === 0) {
    return { 错误: "模型未给出可应用的设计建议（拆分与书脊文案均无变化或无法解析）" };
  }
  return { 条目 };
}
