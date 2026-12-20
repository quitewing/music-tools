import { useCallback, useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import {
  checkCoverImages,
  exportCover,
  openExported,
  pickFolder,
  previewCover,
  toBridgeError,
} from "../api/bridge";
import type { BridgeError, ExportResult } from "../api/types";
import 错误横幅 from "../components/错误横幅";
import { 格式化文件大小 } from "../utils/文件大小";
import { 格式化时长 } from "../utils/时间";
import { 使用项目 } from "../state/项目";

type 格式 = "pdf" | "png" | "jpg";

/** 导出打印页（T1.7，参考原型 06） */
export default function 导出() {
  const 导航 = useNavigate();
  const { 项目 } = 使用项目();
  const [格式, 格式set] = useState<格式>("pdf");
  const [dpi, dpiSet] = useState(300);
  const [含标记, 含标记set] = useState(true);
  const [输出目录, 输出目录set] = useState("");
  const [结果, 结果set] = useState<ExportResult | null>(null);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [打开错误, 打开错误set] = useState<BridgeError | null>(null);
  const [进度, 进度set] = useState<string | null>(null);
  const [忙碌, 忙碌set] = useState(false);
  const [预览svg, 预览svgset] = useState<string>("");
  const [封面图警告, 封面图警告set] = useState<string[]>([]);

  const 布局 = 项目?.coverLayout ?? null;
  const 歌单 = 项目?.trackList ?? null;

  const 总尺寸 = useMemo(() => {
    if (!布局) return { w: 0, h: 0 };
    const w =
      布局.faces.back.wMm + 布局.faces.spine.wMm + 布局.faces.front.wMm + 布局.bleedMm * 2;
    const h =
      Math.max(布局.faces.front.hMm, 布局.faces.back.hMm, 布局.faces.spine.hMm) +
      布局.bleedMm * 2;
    return { w, h };
  }, [布局]);

  // 进入页面时渲染一次预览（与导出同一 SVG 编译器）
  useState(() => {
    if (布局) void previewCover(布局).then(预览svgset).catch(() => {});
  });

  // 封面图分辨率检查（T3.2，FR4-3）：布局或目标 DPI 变化时重查，警告不阻断导出
  useEffect(() => {
    if (!布局) {
      封面图警告set([]);
      return;
    }
    void checkCoverImages(布局, dpi)
      .then(封面图警告set)
      .catch(() => 封面图警告set([]));
  }, [布局, dpi]);

  const 导出动作 = useCallback(async () => {
    if (!布局) return;
    if (!输出目录) {
      错误set({ code: "io", message: "请先选择输出目录" });
      return;
    }
    忙碌set(true);
    错误set(null);
    结果set(null);
    进度set("正在导出…");
    try {
      const result = await exportCover(
        布局,
        {
          format: 格式,
          dpi,
          includeMarks: 含标记,
          outputPath: 输出目录,
        },
        歌单?.albumTitle ?? 项目?.title,
      );
      结果set(result);
      进度set(null);
    } catch (error) {
      错误set(toBridgeError(error));
      进度set(null);
    } finally {
      忙碌set(false);
    }
  }, [布局, 输出目录, 格式, dpi, 含标记, 歌单, 项目]);

  const 选择目录 = useCallback(async () => {
    // Tauri 原生文件夹选择对话框（原 window.prompt 在 Tauri 窗口中不弹出）
    try {
      const dir = await pickFolder();
      if (dir) 输出目录set(dir);
    } catch (error) {
      错误set(toBridgeError(error));
    }
  }, []);

  const 像素估算 = { w: Math.round((总尺寸.w * dpi) / 25.4), h: Math.round((总尺寸.h * dpi) / 25.4) };

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>导出打印</h1>
          <div className="sub">
            {歌单?.albumTitle ?? "未命名专辑"} ·{" "}
            {布局?.template === "custom" ? "自定义尺寸" : "标准 J 卡"}（
            {总尺寸.w.toFixed(0)}×{总尺寸.h.toFixed(0)}mm 含出血）
          </div>
        </div>
        <button className="btn" onClick={() => 导航("/封面设计")}>
          ← 返回封面设计
        </button>
      </div>

      {!布局 && (
        <div className="banner warn" style={{ marginBottom: 14 }}>
          当前项目尚无封面布局。请先到「封面设计」页生成并保存布局。
        </div>
      )}

      {布局 && (
        <div className="grid side">
          <div className="card">
            <h2>导出选项</h2>
            <div className="field">
              <label>文件格式</label>
              <div className="radio-line">
                {(
                  [
                    ["pdf", "PDF（推荐打印）"],
                    ["png", "PNG"],
                    ["jpg", "JPG"],
                  ] as [格式, string][]
                ).map(([值, 名]) => (
                  <label key={值}>
                    <input
                      type="radio"
                      name="format"
                      checked={格式 === 值}
                      onChange={() => 格式set(值)}
                    />
                    {名}
                  </label>
                ))}
              </div>
            </div>
            <div className="field">
              <label>分辨率</label>
              <div className="radio-line">
                {[150, 300, 600].map((值) => (
                  <label key={值}>
                    <input
                      type="radio"
                      name="dpi"
                      checked={dpi === 值}
                      onChange={() => dpiSet(值)}
                    />
                    {值} DPI{值 === 300 ? "（推荐）" : 值 === 150 ? "（草稿）" : "（高质量）"}
                  </label>
                ))}
              </div>
              <div className="hint">
                约 {像素估算.w}×{像素估算.h} px
              </div>
            </div>
            {封面图警告.length > 0 && (
              <div className="banner warn">
                <div style={{ flex: 1 }}>
                  {封面图警告.map((w, i) => (
                    <div key={i}>⚠ {w}</div>
                  ))}
                </div>
              </div>
            )}
            <div className="field">
              <label className="radio-line">
                <input
                  type="checkbox"
                  checked={含标记}
                  onChange={(event) => 含标记set(event.target.checked)}
                />
                包含折线 / 出血标记与尺寸标注
              </label>
            </div>
            <div className="field">
              <label>输出位置</label>
              <div className="row">
                <input
                  className="input"
                  style={{ flex: 1 }}
                  value={输出目录}
                  placeholder="输出目录（绝对路径）"
                  onChange={(event) => 输出目录set(event.target.value)}
                />
                <button className="btn" onClick={() => void 选择目录()}>
                  浏览…
                </button>
              </div>
              <div className="hint">文件名自动按「专辑名-封面-规格-DPI」规则生成。</div>
            </div>
            <button
              className="btn primary"
              disabled={忙碌 || !布局}
              onClick={() => void 导出动作()}
            >
              {忙碌 ? "导出中…" : "导出"}
            </button>
            {进度 && <div className="muted" style={{ marginTop: 8 }}>{进度}</div>}
          </div>

          <div className="card">
            <h2>导出预览</h2>
            <div
              style={{
                overflow: "auto",
                maxHeight: "60vh",
                background: "#f3f4f6",
                borderRadius: 8,
                padding: 12,
              }}
              dangerouslySetInnerHTML={{ __html: 预览svg }}
            />
            <div className="muted" style={{ marginTop: 8, fontSize: 12 }}>
              {总尺寸.w.toFixed(0)} × {总尺寸.h.toFixed(0)} mm（含出血）· {dpi} DPI · 1:1 打印
            </div>
          </div>

          <div>
            {结果 && (
              <div className="card" style={{ marginBottom: 12 }}>
                <h2>✓ 导出完成</h2>
                <div className="mono" style={{ fontSize: 12, wordBreak: "break-all" }}>
                  {结果.path}
                </div>
                <div className="muted" style={{ marginTop: 6, fontSize: 12 }}>
                  {结果.pixelWidth}×{结果.pixelHeight} px ·{" "}
                  {格式化文件大小(结果.fileSizeBytes)}
                </div>
                {结果.warnings.length > 0 && (
                  <div className="banner warn" style={{ marginTop: 10 }}>
                    <div style={{ flex: 1 }}>
                      {结果.warnings.map((w, i) => (
                        <div key={i}>⚠ {w}</div>
                      ))}
                    </div>
                  </div>
                )}
                <div className="row" style={{ gap: 8, marginTop: 10 }}>
                  <button
                    className="btn sm"
                    onClick={() => {
                      打开错误set(null);
                      void openExported(结果.path).catch((error) =>
                        打开错误set(toBridgeError(error)),
                      );
                    }}
                  >
                    📂 打开文件
                  </button>
                </div>
                {打开错误 && (
                  <div className="banner error" style={{ marginTop: 8 }}>
                    {打开错误.message}
                  </div>
                )}
                <div className="banner info" style={{ marginTop: 10 }}>
                  装订提示：沿折线折叠，脊背对折后用双面胶固定。
                </div>
              </div>
            )}
            {错误 && (
              <div className="card">
                <h2>导出失败</h2>
                <错误横幅 错误={错误} 可忽略={() => 错误set(null)} />
                <div className="row" style={{ gap: 8, marginTop: 10 }}>
                  <button className="btn" onClick={() => void 导出动作()}>
                    重试
                  </button>
                  <button className="btn" onClick={() => void 选择目录()}>
                    更改输出位置…
                  </button>
                </div>
              </div>
            )}
            <div className="card">
              <h2>ℹ️ 说明</h2>
              <ul style={{ fontSize: 13, lineHeight: 1.9, paddingLeft: 18 }}>
                <li>预览与导出共用同一 SVG 编译器，所见即所得。</li>
                <li>PDF 页面即物理尺寸，打印时选"实际大小/100%"。</li>
                <li>
                  总时长 {歌单 ? 格式化时长(歌单.totalDurationSec) : "—"} ·{" "}
                  {歌单?.tracks.length ?? 0} 曲
                </li>
              </ul>
            </div>
          </div>
        </div>
      )}
    </div>
  );
 }
