import { useCallback, useState } from "react";
import { useNavigate } from "react-router-dom";
import { importFiles, importFolder, pickFiles, pickFolder, toBridgeError } from "../api/bridge";
import 错误横幅 from "../components/错误横幅";
import type { BridgeError, ImportResult } from "../api/types";
import { 格式化时长 } from "../utils/时间";
import { 使用项目 } from "../state/项目";

const 声道名 = (n: number) => (n === 1 ? "单声道" : n === 2 ? "立体声" : `${n} 声道`);

/** 导入素材页（T1.1，参考原型 02） */
export default function 导入() {
  const 导航 = useNavigate();
  const 从导入初始化 = 使用项目((state) => state.从导入初始化);
  const [结果, 结果set] = useState<ImportResult | null>(null);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [忙碌, 忙碌set] = useState(false);

  const 执行导入 = useCallback(async (loader: () => Promise<unknown>) => {
    忙碌set(true);
    错误set(null);
    try {
      const result = (await loader()) as ImportResult;
      结果set(result);
    } catch (error) {
      错误set(toBridgeError(error));
    } finally {
      忙碌set(false);
    }
  }, []);

  const 选择文件夹 = useCallback(() => {
    void 执行导入(async () => {
      const folder = await pickFolder();
      if (!folder) throw { code: "cancelled", message: "已取消选择" };
      return importFolder(folder);
    });
  }, [执行导入]);

  const 选择文件 = useCallback(() => {
    void 执行导入(async () => {
      const files = await pickFiles();
      if (!files || files.length === 0) throw { code: "cancelled", message: "已取消选择" };
      return importFiles(files);
    });
  }, [执行导入]);

  /** 下一步：把导入结果写入共享状态并跳转歌单核对页（解析在彼处触发） */
  const 下一步 = useCallback(() => {
    if (!结果) return;
    从导入初始化(
      结果,
      null,
      结果.cueFiles[0] ?? null,
      结果.audios.find((a) => a.ok)?.path ?? null,
    );
    导航("/歌单核对");
  }, [结果, 导航, 从导入初始化]);

  const 就绪音频 = 结果?.audios.filter((a) => a.ok) ?? [];
  const 失败音频 = 结果?.audios.filter((a) => !a.ok) ?? [];

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>导入素材</h1>
          <div className="sub">
            {结果 ? `已导入文件夹：${结果.folder}` : "选择专辑文件夹或音频/封面/CUE 文件"}
          </div>
        </div>
        <div className="row">
          <button className="btn" disabled={忙碌} onClick={选择文件}>
            选择文件…
          </button>
          <button className="btn primary" disabled={忙碌 || !结果} onClick={下一步}>
            下一步：识别歌单
          </button>
        </div>
      </div>

      {错误 && 错误.code !== "cancelled" && (
        <div style={{ marginBottom: 14 }}>
          <错误横幅 错误={错误} 可忽略={() => 错误set(null)} />
        </div>
      )}

      {!结果 && (
        <div className="dropzone" style={{ marginBottom: 16 }}>
          <div className="big">将专辑文件夹拖到这里，或点击按钮选择</div>
          <div>支持：WAV / MP3 / FLAC / M4A / OGG 音频、CUE 索引、JPG / PNG / WebP 封面图</div>
          <div className="op">
            <button className="btn primary" disabled={忙碌} onClick={选择文件夹}>
              {忙碌 ? "导入中…" : "选择文件夹…"}
            </button>
            <button className="btn" disabled={忙碌} onClick={选择文件}>
              追加文件…
            </button>
          </div>
        </div>
      )}

      {结果 && (
        <div className="card" style={{ marginBottom: 16 }}>
          <h2>
            📋 探测结果
            <span className="tag muted">
              共 {结果.audios.length + 结果.cueFiles.length + 结果.images.length} 项素材
              {失败音频.length > 0 ? `，${失败音频.length} 项异常` : "，全部就绪"}
            </span>
          </h2>
          <table className="tb" style={{ width: "100%" }}>
            <thead>
              <tr>
                <th>类型</th>
                <th>文件</th>
                <th>探测信息</th>
                <th>状态</th>
                <th>用途</th>
              </tr>
            </thead>
            <tbody>
              {就绪音频.map((probe) => (
                <tr key={probe.path}>
                  <td>🎵 音频</td>
                  <td>{文件名(probe.path)}</td>
                  <td className="mono">
                    {probe.format.toUpperCase()} · {probe.sampleRate}Hz · {声道名(probe.channels)} ·{" "}
                    {格式化时长(probe.durationSec)}
                  </td>
                  <td>
                    <span className="badge ok">可解析</span>
                  </td>
                  <td>整轨音频</td>
                </tr>
              ))}
              {结果.cueFiles.map((path) => (
                <tr key={path}>
                  <td>📑 CUE</td>
                  <td>{文件名(path)}</td>
                  <td className="mono">待 T1.2 解析曲目</td>
                  <td>
                    <span className="badge cue">已复制</span>
                  </td>
                  <td>曲目索引（已复制到项目 assets/）</td>
                </tr>
              ))}
              {结果.images.map((path) => (
                <tr key={path}>
                  <td>🖼 图片</td>
                  <td>{文件名(path)}</td>
                  <td className="mono">已复制到项目 assets/</td>
                  <td>
                    <span className="badge ok">已就绪</span>
                  </td>
                  <td>封面素材（T1.5 使用）</td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="banner info" style={{ marginTop: 12 }}>
            检测到 {结果.cueFiles.length} 个 CUE 文件，将在歌单核对页自动配对同名音频。
          </div>
        </div>
      )}

      {失败音频.length > 0 && (
        <div className="card" style={{ marginBottom: 16 }}>
          <h2>⚠️ 异常素材处理</h2>
          <table className="tb" style={{ width: "100%" }}>
            <thead>
              <tr>
                <th>类型</th>
                <th>文件</th>
                <th>状态</th>
                <th>说明</th>
              </tr>
            </thead>
            <tbody>
              {失败音频.map((probe) => (
                <tr key={probe.path} className="row-warn">
                  <td>🎵 音频</td>
                  <td>{文件名(probe.path)}</td>
                  <td>
                    <span className="badge error">无法解析</span>
                  </td>
                  <td>{probe.error ?? "未知错误"}（可忽略该文件或使用其他音频）</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <div className="banner info">
        提示：大音频文件只做元数据探测，秒级完成；音频内容不会离开本机。
      </div>
    </div>
  );
 }

function 文件名(path: string): string {
  return path.split("/").pop() ?? path;
}
