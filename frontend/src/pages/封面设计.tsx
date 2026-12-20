import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import {
  buildCoverLayout,
  customCoverLayout,
  defaultCoverLayout,
  pickFiles,
  previewCover,
  toBridgeError,
} from "../api/bridge";
import type { BridgeError, CoverElement, CoverLayout, TrackListResult } from "../api/types";
import { getConfig, applyDesignAdvise, checkCoverImages, listSystemFonts } from "../api/bridge";
import AI设计建议弹窗 from "../components/AI设计建议弹窗";
import 错误横幅 from "../components/错误横幅";
import { 使用项目 } from "../state/项目";

type 版面 = "front" | "back" | "spine";

const 版面名: Record<版面, string> = { front: "正面封面", back: "内折页/曲目单", spine: "书脊" };

/** 支持的封面图扩展名 */
const 图片后缀 = /\.(jpe?g|png|webp)$/i;

/**
 * 从布局反推自定义尺寸面板的显示值。
 * 布局只存 customSizeMm（正面+内折页+书脊的总宽与统一高），无三面分宽；
 * 自定义布局时按标准 J 卡比例拆分总宽，标准 J 卡时直接给标准值。
 * 这样「下次进来」面板显示的就是已保存布局的实际尺寸，而非硬编码默认值。
 */
function 从布局取自定义值(布局: CoverLayout | null) {
  if (!布局 || 布局.template !== "custom" || !布局.customSizeMm) {
    return { 正面宽: 65, 内折页宽: 25, 书脊宽: 13.5, 高: 101.5, 出血: 3 };
  }
  // 优先用保存的三面宽度精确回显；旧项目无此字段时才按比例拆分总宽兜底
  const 宽度 = 布局.customFaceWidthsMm;
  if (宽度) {
    return {
      正面宽: 宽度.front,
      内折页宽: 宽度.back,
      书脊宽: 宽度.spine,
      高: 布局.customSizeMm.height,
      出血: 布局.bleedMm,
    };
  }
  const 总宽 = 布局.customSizeMm.width;
  const 高 = 布局.customSizeMm.height;
  // 按标准 J 卡三面比例（65 : 25 : 13.5）拆分总宽
  const 比例和 = 65 + 25 + 13.5;
  const 正面宽 = Math.round((总宽 * (65 / 比例和)) * 10) / 10;
  const 书脊宽 = Math.round((总宽 * (13.5 / 比例和)) * 10) / 10;
  const 内折页宽 = Math.round((总宽 - 正面宽 - 书脊宽) * 10) / 10;
  return { 正面宽, 内折页宽, 书脊宽, 高, 出血: 布局.bleedMm };
}

/** 不可变更新某个面的元素列表 */
function 更新面元素(
  layout: CoverLayout,
  版面: 版面,
  修改: (elements: CoverElement[]) => CoverElement[],
): CoverLayout {
  const faces = { ...layout.faces };
  faces[版面] = { ...faces[版面], elements: 修改(faces[版面].elements) };
  return { ...layout, faces };
}

/** 封面设计页（T1.6，参考原型 05）：三栏布局 + SVG 所见即所得预览 */
export default function 封面设计() {
  const 导航 = useNavigate();
  const { 项目, 更新歌单, 立即保存 } = 使用项目();
  const 保存状态 = 使用项目((s) => s.保存状态);
  const [布局, 布局set] = useState<CoverLayout | null>(null);
  const [svg, svgset] = useState<string>("");
  /** 项目 store 中最近一次写回的布局（打断「项目 → 防抖保存 → setState」自激回环） */
  const 已写回 = useRef<CoverLayout | null>(null);
  const [当前版面, 当前版面set] = useState<版面>("front");
  const [选中下标, 选中下标set] = useState<number | null>(null);
  const [缩放, 缩放set] = useState(1);
  const [显示标记, 显示标记set] = useState(true);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [轨道不同步, 轨道不同步set] = useState(false);
  const 防抖 = useRef<ReturnType<typeof setTimeout> | null>(null);
  const 上次歌单 = useRef<string | null>(null);

  /* ---------- 系统字体列表（字体下拉框，任务外改进） ---------- */
  const [字体列表, 字体列表set] = useState<string[]>([]);
  useEffect(() => {
    void listSystemFonts()
      .then(字体列表set)
      .catch(() => 字体列表set([]));
  }, []);

  /* ---------- AI 设计建议（T2.5） ---------- */
  const [AI弹窗, AI弹窗set] = useState(false);
  const [AI可用, AI可用set] = useState(false);
  const [AI错误, AI错误set] = useState<BridgeError | null>(null);
  const [AI警告, AI警告set] = useState<string[]>([]);
  /** 应用前的 歌单/布局 快照（撤销恢复用） */
  const [AI可撤销, AI可撤销set] = useState(false);
  const 撤销快照 = useRef<{ 布局: CoverLayout; 歌单: TrackListResult } | null>(null);

  useEffect(() => {
    let 取消 = false;
    void getConfig()
      .then((view) => {
        if (取消) return;
        const { llm } = view.config;
        AI可用set(llm.enabled && llm.baseUrl.trim() !== "" && llm.model.trim() !== "");
      })
      .catch(() => {
        if (!取消) AI可用set(false);
      });
    return () => {
      取消 = true;
    };
  }, []);

  /**
   * 当前书脊文案（书脊面第一个文本元素，去掉换行）。
   * 空格保留：布局生成时把「专辑名 · 歌手」逐字竖排（每字一行），
   * 去掉换行后自然还原为「专辑名 · 歌手」原文，用于与模型返回对比。
   */
  const 当前书脊文案 = useMemo(() => {
    if (!布局) return "";
    const 元素 = 布局.faces.spine.elements.find((e) => "text" in e);
    return 元素 && "text" in 元素 ? (元素 as { text: string }).text.replace(/\n/g, "") : "";
  }, [布局]);

  /** 应用勾选的设计建议（后端解析 + 落地；先存快照供撤销） */
  const 应用建议 = useCallback(
    async (勾选: { sides: boolean; spine: boolean }, 响应: string) => {
      if (!布局 || !项目?.trackList) return;
      AI错误set(null);
      AI警告set([]);
      try {
        撤销快照.current = { 布局, 歌单: 项目.trackList };
        const 结果 = await applyDesignAdvise(布局, 项目.trackList, 响应, 勾选.sides, 勾选.spine);
        布局set(结果.layout);
        if (勾选.sides) 更新歌单(结果.trackList);
        AI警告set(结果.warnings);
        AI可撤销set(true);
        AI弹窗set(false);
      } catch (error) {
        AI错误set(toBridgeError(error));
        撤销快照.current = null;
      }
    },
    [布局, 项目?.trackList, 更新歌单],
  );

  /** 撤销上一次建议应用（恢复快照） */
  const 撤销建议 = useCallback(() => {
    const 快照 = 撤销快照.current;
    if (!快照) return;
    布局set(快照.布局);
    if (项目) 更新歌单(快照.歌单);
    撤销快照.current = null;
    AI可撤销set(false);
    AI警告set([]);
  }, [项目, 更新歌单]);

  /** 布局变化 → 300ms 防抖重新预览 + 800ms 防抖自动保存到项目 */
  useEffect(() => {
    if (!布局) return;
    if (防抖.current) clearTimeout(防抖.current);
    防抖.current = setTimeout(() => {
      void previewCover(布局).then(svgset).catch((e) => 错误set(toBridgeError(e)));
    }, 300);
    return () => {
      if (防抖.current) clearTimeout(防抖.current);
    };
  }, [布局]);

  /** 封面图分辨率警告（T3.2，FR4-3）：布局变化 600ms 防抖检查，按 300 DPI 参考。 */
  const [封面图警告, 封面图警告set] = useState<string[]>([]);
  useEffect(() => {
    if (!布局) {
      封面图警告set([]);
      return;
    }
    const 定时器 = setTimeout(() => {
      void checkCoverImages(布局, 300)
        .then(封面图警告set)
        .catch(() => 封面图警告set([]));
    }, 600);
    return () => clearTimeout(定时器);
  }, [布局]);

  // 布局自动持久化：任何变更（自定义尺寸/预设/元素编辑/标记开关）
  // 800ms 防抖写入项目并落盘，下次进入页面/重启应用后保持不变。
  // 注意：写回 store 会改变 项目 引用、触发本 effect 再次执行；若不跳过
  // 「自己刚写回的那份布局」，会形成 setState→effect→setState 无限循环
  // （表现为页面按钮区反复重渲染、文字抖动）。
  const 首次渲染 = useRef(true);
  useEffect(() => {
    if (!布局 || !项目) return;
    if (首次渲染.current) {
      首次渲染.current = false;
      return;
    }
    if (已写回.current === 布局) return;
    const 定时器 = setTimeout(() => {
      已写回.current = 布局;
      使用项目.setState({ 项目: { ...项目, coverLayout: 布局 } });
      void 立即保存();
    }, 800);
    return () => clearTimeout(定时器);
  }, [布局, 项目, 立即保存]);

  /**
   * 进入页面：用歌单 + 封面图生成初始布局。
   * `覆盖封面图`：重新生成时保留用户手动选择的封面图（生成布局默认只认
   * 项目导入的素材图，手动图会被丢弃）；传入 "清除" 表示用户主动重置、不留图。
   */
  const 初始化 = useCallback(
    async (覆盖封面图?: string) => {
      错误set(null);
      try {
        if (项目?.trackList) {
          const 导入图 = 项目.import.images.find((p) => /cover/i.test(p)) ?? 项目.import.images[0];
          const 封面 =
            覆盖封面图 === "清除"
              ? undefined
              : (覆盖封面图 ?? 导入图);
          const { layout, trackList } = await buildCoverLayout(
            项目.trackList,
            项目.import.images.length > 0 || 覆盖封面图 ? 封面 : undefined,
          );
          布局set(layout);
          轨道不同步set(false);
          // A/B 面写回歌单（曲目联动）
          更新歌单(trackList);
          const 新签名 = `${JSON.stringify(trackList.tracks)}|${JSON.stringify([trackList.albumTitle, trackList.artist])}`;
          上次歌单.current = 新签名;
        } else {
          布局set(await defaultCoverLayout());
        }
      } catch (error) {
        错误set(toBridgeError(error));
      }
    },
    [项目, 更新歌单],
  );

  useEffect(() => {
    if (!布局 && 项目) {
      if (项目.coverLayout && 项目.trackList) {
        // 已有保存的布局（含自定义尺寸/手动封面图）→ 恢复并以其为歌单签名基准，
        // 歌单未变时不再重新生成（重新生成会丢掉手动选择的封面图与元素调整）；
        // 歌单变过时由下方同步检测触发重建（重建时保留手动封面图，见 初始化）。
        布局set(项目.coverLayout);
        上次歌单.current = `${JSON.stringify(项目.trackList.tracks)}|${JSON.stringify([项目.trackList.albumTitle, 项目.trackList.artist])}`;
      } else if (项目.coverLayout) {
        布局set(项目.coverLayout);
      } else {
        void 初始化();
      }
    }
  }, [布局, 项目, 初始化]);

  /**
   * 歌单在别的页面被改过（AI 推断/手动编辑曲名、专辑名、歌手）→ 自动重新生成布局。
   * 重建时保留当前布局中的封面图（手动选择或导入素材）；用户主动「重置布局」
   * 则回到默认（导入素材图），传 "清除" 可彻底不留图。
   */
  useEffect(() => {
    if (!布局 || !项目?.trackList) return;
    const 当前曲目 = JSON.stringify(项目.trackList.tracks);
    const 当前信息 = JSON.stringify([项目.trackList.albumTitle, 项目.trackList.artist]);
    const 签名 = `${当前曲目}|${当前信息}`;
    // 上次歌单.current 为空（首次进入/刚恢复保存布局）也参与比对：
    // 与当前歌单不一致说明保存的布局已过时，应重新生成。
    if (上次歌单.current !== 签名) {
      轨道不同步set(true);
      const 现有图 = 布局.faces.front.elements.find((e) => e.kind === "image");
      void 初始化(现有图 && "src" in 现有图 ? (现有图 as { src: string }).src : undefined);
    }
  }, [项目?.trackList, 布局, 初始化]);

  const 元素列表 = 布局?.faces[当前版面].elements ?? [];
  const 选中元素 = 选中下标 !== null ? 元素列表[选中下标] : undefined;

  /** immutable 属性修改 */
  const 改属性 = useCallback(
    (patch: Partial<Extract<CoverElement, { kind: "text" }>> & Partial<Record<string, unknown>>) => {
      if (!布局 || 选中下标 === null) return;
      布局set(
        更新面元素(布局, 当前版面, (elements) =>
          elements.map((element, i) =>
            i === 选中下标 ? ({ ...element, ...patch } as CoverElement) : element,
          ),
        ),
      );
    },
    [布局, 当前版面, 选中下标],
  );

  const 改位置 = useCallback(
    (x: number, y: number) => {
      改属性({ x, y } as never);
    },
    [改属性],
  );

  const 添加文本 = useCallback(() => {
    if (!布局) return;
    const face = 布局.faces[当前版面];
    布局set(
      更新面元素(布局, 当前版面, (elements) => [
        ...elements,
        {
          kind: "text",
          text: "新文本（在右侧属性面板编辑）",
          x: 10,
          y: face.hMm / 2,
          fontFamily: "Noto Sans SC",
          fontSizeMm: 5,
          color: "#111111",
          align: "left",
          maxWidthMm: face.wMm - 20,
          autoWrap: true,
        },
      ]),
    );
    选中下标set(元素列表.length);
  }, [布局, 当前版面, 元素列表.length]);

  /**
   * 选择封面图并放到正面（T2.5 后续改进）：位置/大小由系统固定——
   * 与 layout_from_track_list 同口径（标题区以下、左右留 4mm、距底 4mm），
   * 与上方文字协调。已有封面图则替换源（不堆积）；正面没有图元素时新增。
   */
  const [选图中, 选图中set] = useState(false);
  const 选择封面图 = useCallback(async () => {
    if (!布局 || 选图中) return;
    选图中set(true);
    错误set(null);
    try {
      const 路径们 = await pickFiles();
      const 图片 = 路径们?.find((p) => 图片后缀.test(p));
      if (!图片) return; // 用户取消或没选图片
      布局set(更新面元素(布局, "front", (elements) => {
        const { wMm, hMm } = 布局.faces.front;
        // 标题区底部位置：与 layout_from_track_list 同口径——取正面第一个
        // 文本元素（专辑名）的字号推算单行标题区高度，保证图片与文字协调。
        const 标题 = elements.find((e) => e.kind === "text");
        const 标题字号 = 标题 && "fontSizeMm" in 标题 ? (标题 as { fontSizeMm: number }).fontSizeMm : 8.0;
        const 标题区底 = 10.0 + 标题字号 * 1.35 + 7.0;
        // 固定位置/大小：标题区以下，左右留 4mm、距底 4mm。
        const 固定 = { x: 4.0, y: 标题区底, w: wMm - 8.0, h: hMm - 标题区底 - 4.0 };
        const 图元素 = elements.find((e) => e.kind === "image");
        if (图元素 && 图元素.kind === "image") {
          return elements.map((e) =>
            e.kind === "image" ? { ...e, src: 图片, ...固定 } : e,
          );
        }
        return [
          ...elements,
          { kind: "image", src: 图片, ...固定, crop: { offsetX: 0, offsetY: 0, scale: 1 } },
        ];
      }));
      当前版面set("front");
    } catch (error) {
      错误set(toBridgeError(error));
    } finally {
      选图中set(false);
    }
  }, [布局, 选图中]);

  const 删除选中 = useCallback(() => {
    if (!布局 || 选中下标 === null) return;
    布局set(更新面元素(布局, 当前版面, (elements) => elements.filter((_, i) => i !== 选中下标)));
    选中下标set(null);
  }, [布局, 当前版面, 选中下标]);

  // 标记开关以布局为唯一事实源（避免与布局状态脱同步导致点击无效）
  useEffect(() => {
    if (布局) 显示标记set(布局.showMarks);
  }, [布局]);

  const 切换标记 = useCallback(() => {
    if (!布局) return;
    布局set({ ...布局, showMarks: !布局.showMarks });
  }, [布局]);

  // 自定义尺寸面板（内嵌，替代 window.prompt——Tauri 窗口中 prompt 可能不弹出）
  const [自定义面板, 自定义面板set] = useState(false);
  const [自定义值, 自定义值set] = useState(() => 从布局取自定义值(null));

  /** 恢复已保存布局/应用自定义后，把面板值同步为布局实际尺寸 */
  useEffect(() => {
    自定义值set(从布局取自定义值(布局));
  }, [布局]);

  const 应用自定义 = useCallback(async () => {
    const { 正面宽, 内折页宽, 书脊宽, 高, 出血 } = 自定义值;
    if (
      ![正面宽, 内折页宽, 书脊宽, 高].every((v) => Number.isFinite(v) && v > 0)
    ) {
      错误set({ code: "io", message: "请输入有效的尺寸（毫米，需大于 0）" });
      return;
    }
    if (!布局) return;
    try {
      // 在当前布局上调整尺寸：封面图/标题/曲目等内容全部保留并自适应
      布局set(await customCoverLayout(布局, 正面宽, 内折页宽, 书脊宽, 高, 出血));
      自定义面板set(false);
    } catch (error) {
      错误set(toBridgeError(error));
    }
  }, [自定义值, 布局]);

  /** 预设：常用变体一键填入 */
  const 填入预设 = useCallback((预设: { 正面宽: number; 内折页宽: number; 书脊宽: number; 高: number; 出血: number }) => {
    自定义值set(预设);
    void 应用自定义With(预设);
  }, []);

  const 应用自定义With = useCallback(
    async (值: typeof 自定义值) => {
      if (!布局) return;
      try {
        布局set(
          await customCoverLayout(布局, 值.正面宽, 值.内折页宽, 值.书脊宽, 值.高, 值.出血),
        );
        自定义面板set(false);
      } catch (error) {
        错误set(toBridgeError(error));
      }
    },
    [布局],
  );

  /** 保存布局到项目（不跳转） */
  const 保存布局 = useCallback(async () => {
    if (项目 && 布局) {
      // 布局纳入 project.json 持久化
      使用项目.setState({ 项目: { ...项目, coverLayout: 布局 } });
      await 立即保存();
    }
  }, [项目, 布局, 立即保存]);

  const [保存成功, 保存成功set] = useState(false);
  const 保存成功定时器 = useRef<ReturnType<typeof setTimeout> | null>(null);

  /** 手动保存：成功后留在本页并给出明确反馈（失败不跳转、显示错误） */
  const 手动保存 = useCallback(async () => {
    await 保存布局();
    const { 保存状态: 状态 } = 使用项目.getState();
    if (状态 === "saved") {
      保存成功set(true);
      if (保存成功定时器.current) clearTimeout(保存成功定时器.current);
      保存成功定时器.current = setTimeout(() => 保存成功set(false), 2500);
    }
  }, [保存布局]);

  const 总宽mm = 布局
    ? 布局.faces.back.wMm + 布局.faces.spine.wMm + 布局.faces.front.wMm + 布局.bleedMm * 2
    : 0;
  const 总高mm = 布局
    ? Math.max(布局.faces.front.hMm, 布局.faces.back.hMm, 布局.faces.spine.hMm) + 布局.bleedMm * 2
    : 0;

  const 画布样式 = useMemo(() => {
    // SVG 声明了物理 mm 尺寸，用 px/mm 放大缩小显示
    const pxPerMm = 3.78 * 缩放;
    return { width: 总宽mm * pxPerMm, height: 总高mm * pxPerMm };
  }, [总宽mm, 总高mm, 缩放]);

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>封面设计 · {布局?.template === "custom" ? "自定义尺寸" : "标准 J 卡"}</h1>
          <div className="sub">预览即导出结果（同一份 SVG 渲染）</div>
        </div>
        <div className="row">
          <button className="btn" onClick={() => 导航("/歌单核对")}>
            ← 返回歌单
          </button>
          <button
            className="btn"
            disabled={!布局}
            title="回到默认布局（封面图回到导入素材图；没有素材图则无图）"
            onClick={() => void 初始化("清除")}
          >
            ↺ 重置布局
          </button>
          <button
            className="btn primary"
            disabled={保存状态 === "saving"}
            onClick={() => void 手动保存()}
          >
            {保存状态 === "saving" ? "保存中…" : "保存布局"}
          </button>
          <button
            className="btn primary"
            disabled={保存状态 === "saving"}
            onClick={async () => {
              await 保存布局();
              const { 保存状态: 状态, 错误: 错误项 } = 使用项目.getState();
              // 保存失败时不跳转（留在本页修好再走），成功才去导出。
              if (状态 === "error" || 错误项) return;
              导航("/导出");
            }}
          >
            下一步：导出打印 →
          </button>
        </div>
      </div>

      {错误 && (
        <div style={{ marginBottom: 14 }}>
          <错误横幅 错误={错误} 可忽略={() => 错误set(null)} />
        </div>
      )}
      {封面图警告.length > 0 && (
        <div className="banner warn" style={{ marginBottom: 14 }}>
          <div style={{ flex: 1 }}>
            {封面图警告.map((w, i) => (
              <div key={i}>⚠ {w}</div>
            ))}
          </div>
        </div>
      )}
      {保存成功 && (
        <div className="banner info" style={{ marginBottom: 14 }}>
          ✓ 布局与封面图已保存，下次进入本项目会自动恢复。
        </div>
      )}
      {轨道不同步 && (
        <div className="banner warn" style={{ marginBottom: 14 }}>
          歌单已改动。
          <button className="btn link" onClick={() => void 初始化()}>
            同步曲目文本（重新生成布局）
          </button>
        </div>
      )}

      {!布局 && (
        <div className="banner info">
          {项目?.trackList ? "正在生成初始布局…" : "当前无项目歌单，显示默认 J 卡。请先到歌单核对页确认歌单。"}
        </div>
      )}

      {布局 && (
        <div className="grid side">
          {/* 左栏：规格 + 版面 + 元素列表 */}
          <div>
            <div className="card" style={{ marginBottom: 12 }}>
              <h2>封面规格</h2>
              <div className="field">
                <label>模板</label>
                <div className="row wrap" style={{ gap: 8 }}>
                  <button
                    className={`btn sm${布局.template === "jcard" ? " primary" : ""}`}
                    title={
                      布局.template === "jcard"
                        ? "当前已是标准 J 卡"
                        : "回到标准 J 卡尺寸（保留当前曲目与封面图内容）"
                    }
                    onClick={async () => {
                      // 回到标准 J 卡：保留当前内容（曲目/标题/手动封面图），
                      // 仅改尺寸规格；不能用默认空模板整体替换（会清空封面内容）。
                      if (布局.template === "jcard") return;
                      try {
                        布局set(
                          await customCoverLayout(布局, 65, 25, 13.5, 101.5, 布局.bleedMm),
                        );
                      } catch (error) {
                        错误set(toBridgeError(error));
                      }
                    }}
                  >
                    标准 J 卡
                  </button>
                  <button
                    className={`btn sm${布局.template === "custom" ? " primary" : ""}`}
                    onClick={() => 自定义面板set((v) => !v)}
                  >
                    自定义尺寸…
                  </button>
                </div>
              </div>

              {自定义面板 && (
                <div
                  style={{
                    border: "1px solid var(--border)",
                    borderRadius: 8,
                    padding: 10,
                    marginBottom: 12,
                    background: "#fbfcfe",
                  }}
                >
                  <div className="muted" style={{ fontSize: 12, marginBottom: 8 }}>
                    各面宽度与统一高度（mm）。预设对应常见卡带盒变体。
                  </div>
                  {(
                    [
                      ["正面宽", "正面封面宽"],
                      ["内折页宽", "内折页宽"],
                      ["书脊宽", "书脊宽"],
                      ["高", "高度（三面统一）"],
                      ["出血", "出血"],
                    ] as [keyof typeof 自定义值, string][]
                  ).map(([键, 名]) => (
                    <div className="field" key={键} style={{ marginBottom: 8 }}>
                      <label style={{ fontSize: 12 }}>{名}</label>
                      <input
                        className="input sm"
                        type="number"
                        step={0.5}
                        min={1}
                        value={自定义值[键]}
                        onChange={(event) =>
                          自定义值set({ ...自定义值, [键]: Number(event.target.value) })
                        }
                      />
                    </div>
                  ))}
                  <div className="row wrap" style={{ gap: 6, marginBottom: 8 }}>
                    <button
                      className="btn sm"
                      onClick={() => 填入预设({ 正面宽: 65, 内折页宽: 25, 书脊宽: 13.5, 高: 101.5, 出血: 3 })}
                    >
                      标准
                    </button>
                    <button
                      className="btn sm"
                      onClick={() => 填入预设({ 正面宽: 65, 内折页宽: 25, 书脊宽: 14, 高: 101.5, 出血: 3 })}
                    >
                      加厚书脊
                    </button>
                    <button
                      className="btn sm"
                      onClick={() => 填入预设({ 正面宽: 65, 内折页宽: 38, 书脊宽: 13.5, 高: 101.5, 出血: 3 })}
                    >
                      加深内折页
                    </button>
                  </div>
                  <div className="row" style={{ gap: 8 }}>
                    <button className="btn sm primary" onClick={() => void 应用自定义()}>
                      应用
                    </button>
                    <button className="btn sm" onClick={() => 自定义面板set(false)}>
                      取消
                    </button>
                  </div>
                </div>
              )}
              <label className="radio-line">
                <input
                  type="checkbox"
                  checked={显示标记}
                  onChange={切换标记}
                />
                显示出血 / 折线标记
              </label>
              <div className="field" style={{ marginTop: 10, marginBottom: 0 }}>
                <label>封面图</label>
                <div className="row" style={{ gap: 8 }}>
                  <button
                    className="btn sm"
                    disabled={选图中}
                    title="选择一张图片作为正面封面图；位置与大小由系统固定，与标题文字协调"
                    onClick={() => void 选择封面图()}
                  >
                    {选图中 ? "选择中…" : "🖼 选择封面图…"}
                  </button>
                </div>
                <div className="muted" style={{ fontSize: 12, marginTop: 4 }}>
                  放在正面标题区以下、撑满剩余区域（固定位置/大小）；重复选择会替换当前封面图。
                </div>
              </div>
            </div>

            <div className="card" style={{ marginBottom: 12 }}>
              <h2>版面</h2>
              <div className="row wrap" style={{ gap: 8 }}>
                {(["front", "back", "spine"] as 版面[]).map((面) => (
                  <button
                    key={面}
                    className={`btn sm${当前版面 === 面 ? " primary" : ""}`}
                    onClick={() => {
                      当前版面set(面);
                      选中下标set(null);
                    }}
                  >
                    {版面名[面]}
                  </button>
                ))}
              </div>
            </div>

            <div className="card">
              <h2>元素（点击选中）</h2>
              {元素列表.length === 0 && <div className="muted">此版面暂无元素</div>}
              {元素列表.map((element, i) => (
                <div
                  key={i}
                  className={`row${选中下标 === i ? " active" : ""}`}
                  style={{
                    padding: "6px 8px",
                    borderRadius: 6,
                    cursor: "pointer",
                    background: 选中下标 === i ? "#eaf1fe" : undefined,
                    marginBottom: 4,
                  }}
                  onClick={() => 选中下标set(i)}
                >
                  {元素图标(element)} {元素描述(element)}
                </div>
              ))}
              <div className="row" style={{ marginTop: 8, gap: 8 }}>
                <button className="btn sm" onClick={添加文本}>
                  ＋ 添加文本
                </button>
                <button className="btn sm" disabled={选中下标 === null} onClick={删除选中}>
                  删除选中
                </button>
              </div>
            </div>
          </div>

          {/* 中栏：画布 */}
          <div className="card">
            <div className="row" style={{ marginBottom: 10 }}>
              <button className="btn sm" onClick={() => 缩放set((s) => Math.max(0.3, s - 0.1))}>
                −
              </button>
              <span className="muted">{Math.round(缩放 * 100)}%</span>
              <button className="btn sm" onClick={() => 缩放set((s) => Math.min(2, s + 0.1))}>
                ＋
              </button>
              <span className="spacer" />
              <span className="muted" style={{ fontSize: 12 }}>
                画布 {总宽mm.toFixed(0)}×{总高mm.toFixed(0)} mm（含出血）
              </span>
            </div>
            <div
              style={{
                overflow: "auto",
                maxHeight: "70vh",
                background: "#f3f4f6",
                borderRadius: 8,
                padding: 16,
              }}
            >
              <div
                style={画布样式}
                dangerouslySetInnerHTML={{ __html: svg }}
              />
            </div>
            <div className="muted" style={{ marginTop: 8, fontSize: 12 }}>
              属性面板修改即时生效（300ms 内刷新预览）；预览与导出共用同一 SVG 编译器。
            </div>
          </div>

          {/* 右栏：属性面板 */}
          <div className="card">
            <h2>
              元素属性 · {选中元素 ? 元素类型名(选中元素) : "未选中"}
            </h2>
            {!选中元素 && (
              <div className="muted">在左侧元素列表或画布中选择元素后编辑属性。</div>
            )}
            {选中元素 && "text" in 选中元素 && (
              <>
                <div className="field">
                  <label>文本内容</label>
                  <textarea
                    className="input"
                    rows={4}
                    value={(选中元素 as Extract<CoverElement, { kind: "text" }>).text}
                    onChange={(event) => 改属性({ text: event.target.value } as never)}
                  />
                </div>
                <div className="field">
                  <label>位置 X / Y（mm）</label>
                  <div className="row">
                    <input
                      className="input sm"
                      type="number"
                      value={(选中元素 as { x: number }).x}
                      onChange={(event) => 改位置(Number(event.target.value), (选中元素 as { y: number }).y)}
                    />
                    <input
                      className="input sm"
                      type="number"
                      value={(选中元素 as { y: number }).y}
                      onChange={(event) => 改位置((选中元素 as { x: number }).x, Number(event.target.value))}
                    />
                  </div>
                </div>
                {"fontSizeMm" in 选中元素 && (
                  <div className="field">
                    <label>字号（mm）</label>
                    <div className="row" style={{ gap: 8 }}>
                      <input
                        className="input sm"
                        type="number"
                        step={0.5}
                        min={1}
                        value={(选中元素 as Extract<CoverElement, { kind: "text" }>).fontSizeMm}
                        onChange={(event) => {
                          const 值 = Number(event.target.value);
                          if (Number.isFinite(值) && 值 > 0) {
                            改属性({ fontSizeMm: 值 } as never);
                          }
                        }}
                      />
                      <input
                        type="range"
                        min={2}
                        max={20}
                        step={0.5}
                        style={{ flex: 1 }}
                        value={Math.min(20, Math.max(2, (选中元素 as Extract<CoverElement, { kind: "text" }>).fontSizeMm))}
                        onChange={(event) => 改属性({ fontSizeMm: Number(event.target.value) } as never)}
                      />
                    </div>
                  </div>
                )}
                {"fontFamily" in 选中元素 && (
                  <div className="field">
                    <label>字体</label>
                    <select
                      className="input sm"
                      style={{ width: "100%" }}
                      value={
                        字体列表.includes(
                          (选中元素 as Extract<CoverElement, { kind: "text" }>).fontFamily,
                        )
                          ? (选中元素 as Extract<CoverElement, { kind: "text" }>).fontFamily
                          : "__自定义__"
                      }
                      onChange={(event) => {
                        const 值 = event.target.value;
                        if (值 !== "__自定义__") {
                          改属性({ fontFamily: 值 } as never);
                        }
                      }}
                    >
                      {!字体列表.includes(
                        (选中元素 as Extract<CoverElement, { kind: "text" }>).fontFamily,
                      ) && (
                        <option value="__自定义__">
                          {(选中元素 as Extract<CoverElement, { kind: "text" }>).fontFamily || "（系统未安装）"}
                        </option>
                      )}
                      {字体列表.map((名) => (
                        <option key={名} value={名}>
                          {名}
                        </option>
                      ))}
                    </select>
                  </div>
                )}
                {"align" in 选中元素 && (
                  <div className="field">
                    <label>对齐</label>
                    <select
                      className="input sm"
                      value={(选中元素 as Extract<CoverElement, { kind: "text" }>).align}
                      onChange={(event) =>
                        改属性({ align: event.target.value } as never)
                      }
                    >
                      <option value="left">左对齐</option>
                      <option value="center">居中</option>
                      <option value="right">右对齐</option>
                    </select>
                  </div>
                )}
              </>
            )}
            {选中元素 && "kind" in 选中元素 && 选中元素.kind === "image" && (
              <>
                <div className="field">
                  <label>位置 X / Y（mm）</label>
                  <div className="row">
                    <input
                      className="input sm"
                      type="number"
                      value={选中元素.x}
                      onChange={(event) => 改属性({ x: Number(event.target.value) } as never)}
                    />
                    <input
                      className="input sm"
                      type="number"
                      value={选中元素.y}
                      onChange={(event) => 改属性({ y: Number(event.target.value) } as never)}
                    />
                  </div>
                </div>
                <div className="field">
                  <label>宽 × 高（mm）</label>
                  <div className="row">
                    <input
                      className="input sm"
                      type="number"
                      value={选中元素.w}
                      onChange={(event) => 改属性({ w: Number(event.target.value) } as never)}
                    />
                    <input
                      className="input sm"
                      type="number"
                      value={选中元素.h}
                      onChange={(event) => 改属性({ h: Number(event.target.value) } as never)}
                    />
                  </div>
                </div>
                <div className="field">
                  <label>缩放（crop.scale）</label>
                  <input
                    className="input sm"
                    type="number"
                    step={0.05}
                    value={选中元素.crop.scale}
                    onChange={(event) =>
                      改属性({
                        crop: { ...选中元素.crop, scale: Number(event.target.value) },
                      } as never)
                    }
                  />
                </div>
                <div className="field">
                  <label>源图</label>
                  <div className="muted mono" style={{ fontSize: 12 }}>
                    {选中元素.src.split("/").pop()}
                  </div>
                </div>
              </>
            )}
            {选中元素 && "kind" in 选中元素 && 选中元素.kind === "divider" && (
              <div className="field">
                <label>长度 / 粗细（mm）</label>
                <div className="row">
                  <input
                    className="input sm"
                    type="number"
                    value={选中元素.lengthMm}
                    onChange={(event) => 改属性({ lengthMm: Number(event.target.value) } as never)}
                  />
                  <input
                    className="input sm"
                    type="number"
                    step={0.1}
                    value={选中元素.thicknessMm}
                    onChange={(event) =>
                      改属性({ thicknessMm: Number(event.target.value) } as never)
                    }
                  />
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* AI 设计建议卡片（参考原型 05：建议 + 逐条选择 + 撤销） */}
      {布局 && (
        <div className="card" style={{ marginTop: 14 }}>
          <h2>✨ AI 设计建议</h2>
          {AI错误 && (
            <div style={{ marginBottom: 8 }}>
              <错误横幅 错误={AI错误} 前缀="AI 设计建议失败：" 可忽略={() => AI错误set(null)} />
            </div>
          )}
          {AI警告.length > 0 && (
            <div className="banner warn" style={{ marginBottom: 8 }}>
              {AI警告.map((w, i) => (
                <div key={i}>⚠ {w}</div>
              ))}
            </div>
          )}
          <div className="muted" style={{ fontSize: 12, marginBottom: 8 }}>
            由大模型给出 A/B 面拆分与书脊文案建议，逐条确认后应用；建议仅文本信息发送至大模型，
            采纳前不会改动布局。
          </div>
          <div className="row" style={{ gap: 8 }}>
            <button
              className="btn primary sm"
              disabled={!AI可用 || !项目?.trackList || 项目.trackList.tracks.length === 0}
              title={
                AI可用
                  ? "获取大模型设计建议（结果需逐条确认）"
                  : "大模型未启用或未完成配置，请在「设置」中开启"
              }
              onClick={() => {
                AI错误set(null);
                AI弹窗set(true);
              }}
            >
              查看并逐条选择…
            </button>
            <button className="btn sm" disabled={!AI可撤销} onClick={撤销建议}>
              ↩ 撤销上次建议
            </button>
          </div>
        </div>
      )}

      {AI弹窗 && 布局 && 项目?.trackList && (
        <AI设计建议弹窗
          trackList={项目.trackList}
          当前书脊文案={当前书脊文案}
          规格={布局.template === "jcard" ? "磁带标准 J 卡（三折页）" : "自定义尺寸 J 卡"}
          onCancel={() => AI弹窗set(false)}
          onApply={(勾选, 响应) => void 应用建议(勾选, 响应)}
        />
      )}
    </div>
  );
}

function 元素图标(element: CoverElement): string {
  switch (element.kind) {
    case "image":
      return "🖼";
    case "text":
      return "🅰";
    default:
      return "➖";
  }
}

function 元素描述(element: CoverElement): string {
  switch (element.kind) {
    case "image":
      return `封面图 ${element.src.split("/").pop() ?? ""}`;
    case "text":
      return element.text.split("\n")[0].slice(0, 18) || "（空文本）";
    default:
      return "分割线";
  }
}

function 元素类型名(element: CoverElement): string {
  switch (element.kind) {
    case "image":
      return "封面图";
    case "text":
      return "文本";
    default:
      return "分割线";
  }
}
