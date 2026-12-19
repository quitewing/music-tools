import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import {
  buildCoverLayout,
  customCoverLayout,
  defaultCoverLayout,
  previewCover,
  toBridgeError,
} from "../api/bridge";
import type { BridgeError, CoverElement, CoverLayout } from "../api/types";
import { 使用项目 } from "../state/项目";

type 版面 = "front" | "back" | "spine";

const 版面名: Record<版面, string> = { front: "正面封面", back: "内折页/曲目单", spine: "书脊" };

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
  const [布局, 布局set] = useState<CoverLayout | null>(null);
  const [svg, svgset] = useState<string>("");
  const [当前版面, 当前版面set] = useState<版面>("front");
  const [选中下标, 选中下标set] = useState<number | null>(null);
  const [缩放, 缩放set] = useState(1);
  const [显示标记, 显示标记set] = useState(true);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [轨道不同步, 轨道不同步set] = useState(false);
  const 防抖 = useRef<ReturnType<typeof setTimeout> | null>(null);
  const 上次歌单 = useRef<string | null>(null);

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

  // 布局自动持久化：任何变更（自定义尺寸/预设/元素编辑/标记开关）
  // 800ms 防抖写入项目并落盘，下次进入页面/重启应用后保持不变。
  const 首次渲染 = useRef(true);
  useEffect(() => {
    if (!布局 || !项目) return;
    if (首次渲染.current) {
      首次渲染.current = false;
      return;
    }
    const 定时器 = setTimeout(() => {
      使用项目.setState({ 项目: { ...项目, coverLayout: 布局 } });
      void 立即保存();
    }, 800);
    return () => clearTimeout(定时器);
  }, [布局, 项目, 立即保存]);

  /** 进入页面：用歌单 + 封面图生成初始布局 */
  const 初始化 = useCallback(async () => {
    错误set(null);
    try {
      if (项目?.trackList) {
        const cover = 项目.import.images.find((p) => /cover/i.test(p)) ?? 项目.import.images[0];
        const { layout, trackList } = await buildCoverLayout(
          项目.trackList,
          项目.import.images.length > 0 ? cover : undefined,
        );
        布局set(layout);
        轨道不同步set(false);
        // A/B 面写回歌单（曲目联动）
        更新歌单(trackList);
        const 新签名 = `${JSON.stringify(trackList.tracks)}|${JSON.stringify([trackList.albumTitle, trackList.artist])}`;
        上次歌单.current = 新签名;
        console.debug("[封面] 初始化完成", {
          入参专辑: 项目.trackList.albumTitle,
          入参歌手: 项目.trackList.artist,
          返回专辑: trackList.albumTitle,
          返回歌手: trackList.artist,
          签名一致: 新签名 === `${JSON.stringify(项目.trackList.tracks)}|${JSON.stringify([项目.trackList.albumTitle, 项目.trackList.artist])}`,
        });
      } else {
        布局set(await defaultCoverLayout());
      }
    } catch (error) {
      错误set(toBridgeError(error));
    }
  }, [项目, 更新歌单]);

  useEffect(() => {
    if (!布局 && 项目) {
      if (项目.coverLayout && 项目.trackList) {
        // 已有保存的布局（含自定义尺寸）→ 先恢复，再由下方同步检测决定是否重新生成。
        // 注意：不能在这里无条件恢复——若歌单在保存布局之后又被改过（AI 推断/手动编辑），
        // 必须用最新歌单重新生成，否则封面永远停留在旧内容。
        布局set(项目.coverLayout);
        上次歌单.current = ""; // 强制下方同步检测在首次渲染时比对并可能重新生成
      } else if (项目.coverLayout) {
        布局set(项目.coverLayout);
      } else {
        void 初始化();
      }
    }
  }, [布局, 项目, 初始化]);

  /**
   * 歌单在别的页面被改过（AI 推断/手动编辑曲名、专辑名、歌手）→ 自动重新生成布局。
   * 保留用户已手动调整过的布局尺寸（自定义尺寸场景），仅刷新文本内容元素。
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
      void 初始化();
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

  const 删除选中 = useCallback(() => {
    if (!布局 || 选中下标 === null) return;
    布局set(更新面元素(布局, 当前版面, (elements) => elements.filter((_, i) => i !== 选中下标)));
    选中下标set(null);
  }, [布局, 当前版面, 选中下标]);

  const 切换标记 = useCallback(() => {
    if (!布局) return;
    布局set({ ...布局, showMarks: !布局.showMarks });
    显示标记set(!布局.showMarks);
  }, [布局]);

  // 自定义尺寸面板（内嵌，替代 window.prompt——Tauri 窗口中 prompt 可能不弹出）
  const [自定义面板, 自定义面板set] = useState(false);
  const [自定义值, 自定义值set] = useState({
    正面宽: 65,
    内折页宽: 25,
    书脊宽: 13.5,
    高: 101.5,
    出血: 3,
  });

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

  const 保存并返回 = useCallback(async () => {
    await 保存布局();
    导航("/歌单核对");
  }, [保存布局, 导航]);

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
          <button className="btn" disabled={!布局} onClick={() => void 初始化()}>
            ↺ 重置布局
          </button>
          <button className="btn primary" onClick={() => void 保存并返回()}>
            保存布局 →
          </button>
          <button
            className="btn primary"
            onClick={async () => {
              await 保存布局();
              导航("/导出");
            }}
          >
            下一步：导出打印 →
          </button>
        </div>
      </div>

      {错误 && (
        <div className="banner error" style={{ marginBottom: 14 }}>
          [{错误.code}] {错误.message}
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
                    onClick={async () => 布局set(await defaultCoverLayout())}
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
                    <input
                      className="input sm"
                      type="number"
                      step={0.5}
                      value={(选中元素 as Extract<CoverElement, { kind: "text" }>).fontSizeMm}
                      onChange={(event) => 改属性({ fontSizeMm: Number(event.target.value) } as never)}
                    />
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
