import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import {
  analyzeSilence,
  cancelJob,
  getConfig,
  parseCue,
  subscribeJob,
  toBridgeError,
} from "../api/bridge";
import type {
  BridgeError,
  JobProgressPayload,
  SilenceParams,
  Track,
  TrackListResult,
  TrackSource,
} from "../api/types";
import { 格式化分秒, 格式化时长 } from "../utils/时间";
import { 默认分轨参数, 合并分轨结果 } from "../utils/分轨";
import 分轨时间轴 from "../components/分轨时间轴";
import 分轨参数弹窗 from "../components/分轨参数弹窗";
import AI曲目建议弹窗, { type AI建议场景 } from "../components/AI曲目建议弹窗";
import { 解析素材信息 } from "../utils/素材信息";
import { 使用项目 } from "../state/项目";

let 自增 = 0;
function 新曲目id(): string {
  自增 += 1;
  return `manual-${Date.now()}-${自增}`;
}

/** 重新连续编号 */
function 重编号(tracks: Track[]): Track[] {
  return tracks.map((t, i) => ({ ...t, index: i + 1 }));
}

/** 歌单核对页（T1.4 可编辑，参考原型 03） */
export default function 歌单核对() {
  const 导航 = useNavigate();
  const { 项目, 保存状态, 错误, 警告, 从导入初始化, 更新歌单, 立即保存, 清除错误 } = 使用项目();
  const [解析错误, 解析错误set] = useState<BridgeError | null>(null);
  const [忙碌, 忙碌set] = useState(false);
  const [删除确认, 删除确认set] = useState<string | null>(null);

  /* ---------- 静音分轨（T2.2） ---------- */
  const [分轨中, 分轨中set] = useState(false);
  const [分轨进度, 分轨进度set] = useState<{ currentSec: number; totalSec: number; foundSplits: number } | null>(null);
  const [分轨错误, 分轨错误set] = useState<BridgeError | null>(null);
  const [显示参数弹窗, 显示参数弹窗set] = useState(false);
  const [分轨参数, 分轨参数set] = useState<SilenceParams>(默认分轨参数);
  const [高亮曲目, 高亮曲目set] = useState<number | null>(null);
  /** 用户显式编辑过的专辑信息（优先于文件名解析显示） */
  const [解析覆盖, 解析覆盖set] = useState<{ album?: string; artist?: string }>({});
  const 取消中 = useRef(false);
  /** 当前分轨任务 id（从首个进度事件获得，供取消使用） */
  const 当前jobId = useRef<string | null>(null);
  /* ---------- AI 曲目建议（T2.4） ---------- */
  const [AI弹窗场景, AI弹窗场景set] = useState<AI建议场景 | null>(null);
  const [AI可用, AI可用set] = useState(false);

  const 歌单 = 项目?.trackList ?? null;
  const 是分轨模式 = Boolean(项目 && !项目.cuePath && 项目.audioPath);

  /** LLM 是否可用（设置中启用且配置完整）；不可用时 AI 按钮置灰（FR5 降级） */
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
  }, [项目]);

  /** 发起/重新分轨（参数可覆盖）；进度事件驱动 UI，曲名按起点就近继承 */
  const 发起分轨 = useCallback(
    async (参数: SilenceParams) => {
      if (!项目?.audioPath || 分轨中) return;
      分轨中set(true);
      分轨错误set(null);
      分轨进度set({ currentSec: 0, totalSec: 0, foundSplits: 0 });
      取消中.current = false;
      const 旧歌单 = 项目.trackList;
      当前jobId.current = null;
      try {
        // 订阅全部任务事件，按 kind="silence" 过滤（jobId 由后端生成）。
        // 注意：subscribeJob 需在 analyzeSilence 之前建立，事件先于返回值到达。
        const 订阅 = await subscribeJob(undefined, {
          onProgress: (payload: JobProgressPayload) => {
            if (payload.kind !== "silence") return;
            当前jobId.current = payload.jobId;
            分轨进度set({
              currentSec: payload.progress * (旧歌单?.totalDurationSec ?? 0),
              totalSec: 旧歌单?.totalDurationSec ?? 0,
              foundSplits: 从进度消息取切分点(payload.message),
            });
          },
        });
        try {
          const 结果 = await analyzeSilence(项目.audioPath!, 参数);
          if (取消中.current) return; // 取消后不覆盖歌单
          const 合并 = 合并分轨结果(旧歌单, 结果);
          if (项目) 更新歌单(合并);
        } finally {
          await 订阅.cancel();
        }
      } catch (error) {
        const bridge = toBridgeError(error);
        if (bridge.code !== "cancelled") 分轨错误set(bridge);
      } finally {
        分轨中set(false);
        分轨进度set(null);
      }
    },
    [项目, 分轨中, 更新歌单],
  );

  /** 取消分轨：协作取消后端任务并停止进度展示 */
  const 取消分轨 = useCallback(async () => {
    取消中.current = true;
    try {
      // 后端按 jobId 取消；jobId 从首个进度事件中获得。
      if (当前jobId.current) await cancelJob(当前jobId.current);
    } catch {
      /* 取消失败不阻断 UI（任务可能已结束） */
    }
    分轨中set(false);
    分轨进度set(null);
  }, []);

  const 解析 = useCallback(
    async (cue: string, audio: string | null) => {
      忙碌set(true);
      解析错误set(null);
      try {
        const result = await parseCue(cue, audio ?? undefined);
        if (项目) 更新歌单(result);
        else
          从导入初始化(
            { folder: "", audios: [], cueFiles: [], images: [], others: [] },
            result,
            cue,
            audio,
          );
      } catch (error) {
        解析错误set(toBridgeError(error));
      } finally {
        忙碌set(false);
      }
    },
    [项目, 更新歌单, 从导入初始化],
  );

  useEffect(() => {
    if (项目 && !项目.trackList && 项目.cuePath) {
      void 解析(项目.cuePath, 项目.audioPath);
    }
  }, [项目, 解析]);

  /** 编辑歌单的统一入口：重编号 + 触发防抖保存 */
  const 提交歌单 = useCallback(
    (tracks: Track[], 附加?: Partial<TrackListResult>) => {
      if (!项目) return;
      const 基础 = 项目.trackList ?? {
        tracks: [],
        totalDurationSec: 0,
        warnings: [],
      };
      const 新曲目 = 重编号(tracks);
      const 总时长 = 新曲目.reduce((sum, t) => sum + t.durationSec, 0);
      更新歌单({ ...基础, ...附加, tracks: 新曲目, totalDurationSec: 总时长 });
    },
    [项目, 更新歌单],
  );

  /** 修改专辑名/歌手（写入歌单字段并持久化；空串视为清除） */
  const 改专辑信息 = useCallback(
    (键: "albumTitle" | "artist", 值: string) => {
      if (!歌单) return;
      const 净 = 值.trim();
      更新歌单({ ...歌单, [键]: 净 === "" ? undefined : 净 });
      // 同步文件名解析缓存：用户显式编辑后，显示值跟随输入（不再被解析值覆盖）。
      if (键 === "albumTitle") 解析覆盖set((旧) => ({ ...旧, album: 净 || undefined }));
      else 解析覆盖set((旧) => ({ ...旧, artist: 净 || undefined }));
    },
    [歌单, 更新歌单],
  );

  const 改曲名 = useCallback(
    (id: string, 标题: string) => {
      if (!歌单) return;
      提交歌单(歌单.tracks.map((t) => (t.id === id ? { ...t, title: 标题 } : t)));
    },
    [歌单, 提交歌单],
  );

  const 改面 = useCallback(
    (id: string, 面: "A" | "B" | "") => {
      if (!歌单) return;
      提交歌单(
        歌单.tracks.map((t) =>
          t.id === id ? { ...t, side: 面 === "" ? undefined : (面 as "A" | "B") } : t,
        ),
      );
    },
    [歌单, 提交歌单],
  );

  const 移动 = useCallback(
    (index: number, 方向: -1 | 1) => {
      if (!歌单) return;
      const 目标 = index + 方向;
      if (目标 < 0 || 目标 >= 歌单.tracks.length) return;
      const 新 = [...歌单.tracks];
      [新[index], 新[目标]] = [新[目标], 新[index]];
      提交歌单(新);
    },
    [歌单, 提交歌单],
  );

  const 删除 = useCallback(
    (id: string) => {
      if (!歌单) return;
      删除确认set(null);
      提交歌单(歌单.tracks.filter((t) => t.id !== id));
    },
    [歌单, 提交歌单],
  );

  /** 应用 AI 清理结果：仅勾选条目写入，来源标记为 llm（徽标可见，T2.4 要点 3） */
  const 应用清理建议 = useCallback(
    (映射: Map<string, string>) => {
      if (!歌单) return;
      AI弹窗场景set(null);
      提交歌单(
        歌单.tracks.map((t) =>
          映射.has(t.id)
            ? { ...t, title: 映射.get(t.id)!, source: "llm" as TrackSource }
            : t,
        ),
      );
    },
    [歌单, 提交歌单],
  );

  /** 应用 AI 推断结果：只填名称不改时间轴（与切分时间轴解耦） */
  const 应用推断建议 = useCallback(
    (映射: Map<string, string>) => {
      if (!歌单) return;
      AI弹窗场景set(null);
      提交歌单(
        歌单.tracks.map((t, i) => {
          const 新名 = 映射.get(`infer-${i}`);
          return 新名 !== undefined ? { ...t, title: 新名, source: "llm" as TrackSource } : t;
        }),
      );
    },
    [歌单, 提交歌单],
  );

  const 手动添加 = useCallback(() => {
    if (!歌单) return;
    const 上一首 = 歌单.tracks[歌单.tracks.length - 1];
    const 起点 = 上一首 ? 上一首.startSec + 上一首.durationSec : 0;
    提交歌单([
      ...歌单.tracks,
      {
        id: 新曲目id(),
        index: 歌单.tracks.length + 1,
        title: "新曲目（双击改名）",
        startSec: 起点,
        durationSec: 0,
        source: "manual" as TrackSource,
      },
    ]);
  }, [歌单, 提交歌单]);

  const 校验警告 = useMemo(() => {
    if (!歌单 || 歌单.tracks.length === 0) return [];
    const 警告列表: string[] = [];
    const tracks = 歌单.tracks;
    for (let i = 1; i < tracks.length; i++) {
      if (tracks[i].startSec < tracks[i - 1].startSec) {
        警告列表.push(`曲目 ${i + 1}《${tracks[i].title}》起始时间早于前一首`);
      } else if (tracks[i].startSec < tracks[i - 1].startSec + tracks[i - 1].durationSec - 0.01) {
        警告列表.push(`曲目 ${i + 1}《${tracks[i].title}》与前一首时间重叠`);
      }
    }
    return 警告列表;
  }, [歌单]);

  const 曲目 = 歌单?.tracks ?? [];
  const 平均时长 = 曲目.length > 0 ? (歌单?.totalDurationSec ?? 0) / 曲目.length : 0;

  /**
   * 专辑名/歌手展示值：分轨结果不含这两个字段（静音分析只看音频），
   * 回退到文件名解析（抓轨命名含歌手/专辑/年份）；CUE 解析结果自带则直接用。
   */
  const 素材解析 = useMemo(() => {
    const 路径 = 项目?.audioPath ?? 项目?.cuePath;
    return 路径 ? 解析素材信息(文件名(路径)) : {};
  }, [项目]);
  // 用户显式编辑过的字段优先于文件名解析（避免输入被解析值"弹回"）。
  const 显示专辑名 = 歌单?.albumTitle ?? 解析覆盖.album ?? 素材解析.album;
  const 显示歌手 = 歌单?.artist ?? 解析覆盖.artist ?? 素材解析.artist;
  const 显示年份 = 素材解析.year;

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>{是分轨模式 ? "歌单核对 · 静音分轨结果" : "歌单核对 · CUE 解析结果"}</h1>
          <div className="sub">
            {是分轨模式
              ? `未检测到 CUE 文件，可对整轨音频 ${项目?.audioPath ? 文件名(项目.audioPath) : "（未知）"} 进行静音检测分轨`
              : `来源：${项目?.cuePath ? 文件名(项目.cuePath) : "未选择 CUE"}`}
          </div>
        </div>
        <div className="row">
          <button className="btn" onClick={() => 导航("/我的项目")}>
            ← 我的项目
          </button>
          {项目?.cuePath && (
            <button className="btn" disabled={忙碌} onClick={() => 项目.cuePath && void 解析(项目.cuePath, 项目.audioPath)}>
              ↩ 重新解析
            </button>
          )}
          {是分轨模式 && (
            <>
              <button className="btn" disabled={分轨中} onClick={() => 显示参数弹窗set(true)}>
                ⚙ 分轨参数…
              </button>
              {分轨中 ? (
                <button className="btn" onClick={() => void 取消分轨()}>
                  ✕ 取消分轨
                </button>
              ) : (
                <button
                  className="btn"
                  disabled={!项目?.audioPath}
                  onClick={() => void 发起分轨(分轨参数)}
                >
                  {歌单 && 歌单.tracks.some((t) => t.source === "silence") ? "↻ 重新分轨" : "▶ 开始静音分轨"}
                </button>
              )}
            </>
          )}
          <button className="btn" disabled={!歌单} onClick={手动添加}>
            ＋ 手动添加曲目
          </button>
          {是分轨模式 ? (
            <button
              className="btn"
              disabled={!AI可用 || 分轨中 || 曲目.length === 0}
              title={AI可用 ? "用大模型推断曲目名（结果需逐条确认）" : "大模型未启用或未完成配置，请在「设置」中开启"}
              onClick={() => AI弹窗场景set("track-infer")}
            >
              ✨ AI 推断曲目名
            </button>
          ) : (
            曲目.some((t) => 疑似杂质(t.title)) && (
              <button
                className="btn"
                disabled={!AI可用 || 曲目.length === 0}
                title={AI可用 ? "用大模型清理曲名杂质（结果需逐条确认）" : "大模型未启用或未完成配置，请在「设置」中开启"}
                onClick={() => AI弹窗场景set("track-clean")}
              >
                ✨ AI 清理曲名
              </button>
            )
          )}
          <span className="muted" style={{ fontSize: 12, minWidth: 72 }}>
            {保存状态 === "saving" && "保存中…"}
            {保存状态 === "saved" && "✓ 已自动保存"}
            {保存状态 === "error" && "保存失败"}
          </span>
          <button
            className="btn primary"
            disabled={!歌单 || 曲目.length === 0}
            onClick={() => {
              // 封面布局生成读取的是歌单字段（albumTitle/artist），
              // 而分轨结果本身不含这两个字段（页面上的显示值来自文件名解析回退）。
              // 跳转前把显示值写回歌单字段并立即保存，避免封面显示「未命名专辑」。
              if (!歌单) return;
              let 提交值 = 歌单;
              const 专辑 = (显示专辑名 ?? "").trim();
              const 歌手 = (显示歌手 ?? "").trim();
              if (专辑 && 专辑 !== (歌单.albumTitle ?? "")) 提交值 = { ...提交值, albumTitle: 专辑 };
              if (歌手 && 歌手 !== (歌单.artist ?? "")) 提交值 = { ...提交值, artist: 歌手 };
              if (提交值 !== 歌单) 更新歌单(提交值);
              void 立即保存();
              导航("/封面设计");
            }}
          >
            确认歌单，去设计封面 →
          </button>
        </div>
      </div>

      {(错误 || 解析错误) && (
        <div className="banner error" style={{ marginBottom: 14 }}>
          [{(解析错误 ?? 错误)!.code}] {(解析错误 ?? 错误)!.message}
          <button className="btn link" style={{ marginLeft: 8 }} onClick={清除错误}>
            忽略
          </button>
        </div>
      )}
      {分轨错误 && (
        <div className="banner error" style={{ marginBottom: 14 }}>
          [{分轨错误.code}] 静音分轨失败：{分轨错误.message}
          <button className="btn link" style={{ marginLeft: 8 }} onClick={() => 分轨错误set(null)}>
            忽略
          </button>
        </div>
      )}
      {是分轨模式 && 分轨中 && 分轨进度 && (
        <div className="card" style={{ marginBottom: 16 }}>
          <div className="row" style={{ justifyContent: "space-between", marginBottom: 8 }}>
            <strong>分轨进度</strong>
            <span className="muted mono" style={{ fontSize: 13 }}>
              {格式化时长(分轨进度.currentSec)} / {格式化时长(分轨进度.totalSec)} · 已发现{" "}
              {分轨进度.foundSplits} 个切分点
            </span>
          </div>
          <div className="progress">
            <i
              style={{
                width: `${Math.min(
                  100,
                  分轨进度.totalSec > 0 ? (分轨进度.currentSec / 分轨进度.totalSec) * 100 : 2,
                )}%`,
              }}
            />
          </div>
          <div className="muted" style={{ fontSize: 12, marginTop: 8 }}>
            分块流式解码（1 秒块），内存占用恒定；完成前即可看到已切出的曲目。
          </div>
        </div>
      )}
      {警告 && (
        <div className="banner warn" style={{ marginBottom: 14 }}>
          {警告}
        </div>
      )}

      {!项目 && (
        <div className="banner warn" style={{ marginBottom: 14 }}>
          尚未导入素材。请先回「导入素材」页选择专辑文件夹。
        </div>
      )}

      {项目 && !歌单 && !解析错误 && (
        <div className="banner info" style={{ marginBottom: 14 }}>
          {项目.cuePath
            ? "正在解析 CUE…"
            : 是分轨模式
              ? "未检测到 CUE 文件。点击右上方「▶ 开始静音分轨」对整轨音频自动切分，或直接「＋ 手动添加曲目」。"
              : "未检测到 CUE 文件，且未找到可分轨的音频；可点「＋ 手动添加曲目」创建空歌单。"}
        </div>
      )}

      {是分轨模式 && 歌单 && 歌单.tracks.length > 0 && (
        <分轨时间轴
          总时长={歌单.totalDurationSec}
          静音段={歌单.silence ?? []}
          曲目={歌单.tracks}
          高亮序号={高亮曲目}
          onSelect={(序号) => {
            高亮曲目set(序号);
            // 滚动定位到对应曲目行
            const 行 = document.querySelector(`[data-曲目行="${序号 + 1}"]`);
            行?.scrollIntoView({ behavior: "smooth", block: "center" });
          }}
        />
      )}

      {项目 && !歌单 && (
        <div style={{ marginBottom: 14 }}>
          <button className="btn" onClick={手动添加} disabled>
            手动创建歌单（T1.4 最简版：有 CUE 解析失败时可改用）
          </button>
        </div>
      )}

      {歌单 && (
        <>
          <div className="card" style={{ marginBottom: 16 }}>
            <div className="grid c3">
              <div className="field" style={{ marginBottom: 0 }}>
                <label>专辑名{显示年份 ? `（${显示年份}）` : ""}</label>
                <input
                  className="input sm"
                  style={{ width: "100%" }}
                  value={显示专辑名 ?? ""}
                  placeholder="（未标注，可输入）"
                  onChange={(event) => 改专辑信息("albumTitle", event.target.value)}
                />
              </div>
              <div className="field" style={{ marginBottom: 0 }}>
                <label>歌手</label>
                <input
                  className="input sm"
                  style={{ width: "100%" }}
                  value={显示歌手 ?? ""}
                  placeholder="（未标注，可输入）"
                  onChange={(event) => 改专辑信息("artist", event.target.value)}
                />
              </div>
              <div className="field" style={{ marginBottom: 0 }}>
                <label>曲目数 / 总时长</label>
                <div>
                  {曲目.length} 首 · {格式化时长(歌单.totalDurationSec)}
                </div>
              </div>
            </div>
          </div>

          <div className="card" style={{ marginBottom: 16 }}>
            <table className="tb" style={{ width: "100%" }}>
              <thead>
                <tr>
                  <th style={{ width: 40 }}>#</th>
                  <th>曲名（可直接编辑）</th>
                  <th style={{ width: 100 }}>起始时间</th>
                  <th style={{ width: 90 }}>时长</th>
                  <th style={{ width: 70 }}>面</th>
                  <th style={{ width: 80 }}>来源</th>
                  <th style={{ width: 130 }}>操作</th>
                </tr>
              </thead>
              <tbody>
                {曲目.map((track, i) => (
                  <tr
                    key={track.id}
                    data-testid="歌单行"
                    data-曲目行={track.index}
                    style={高亮曲目 === track.index ? { background: "#eaf2fd" } : undefined}
                  >
                    <td>{track.index}</td>
                    <td>
                      <input
                        className="input sm"
                        style={{ width: "100%" }}
                        value={track.title}
                        onChange={(event) => 改曲名(track.id, event.target.value)}
                      />
                    </td>
                    <td className="mono">{格式化分秒(track.startSec)}</td>
                    <td className="mono">{格式化分秒(track.durationSec)}</td>
                    <td>
                      <select
                        className="input sm"
                        value={track.side ?? ""}
                        onChange={(event) =>
                          改面(track.id, event.target.value as "A" | "B" | "")
                        }
                      >
                        <option value="">–</option>
                        <option value="A">A</option>
                        <option value="B">B</option>
                      </select>
                    </td>
                    <td>
                      <span className={`badge ${track.source}`}>{来源名(track.source)}</span>
                    </td>
                    <td>
                      <div className="row" style={{ gap: 4 }}>
                        <button
                          className="btn link"
                          disabled={i === 0}
                          onClick={() => 移动(i, -1)}
                          title="上移"
                        >
                          ↑
                        </button>
                        <button
                          className="btn link"
                          disabled={i === 曲目.length - 1}
                          onClick={() => 移动(i, 1)}
                          title="下移"
                        >
                          ↓
                        </button>
                        {删除确认 === track.id ? (
                          <>
                            <button className="btn link danger" onClick={() => 删除(track.id)}>
                              确认删除
                            </button>
                            <button className="btn link" onClick={() => 删除确认set(null)}>
                              取消
                            </button>
                          </>
                        ) : (
                          <button className="btn link danger" onClick={() => 删除确认set(track.id)}>
                            删除
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <div className="row" style={{ marginTop: 12 }}>
              <span className="muted">{曲目.length} 首曲目</span>
              <span className="spacer" />
              <span className="muted">平均曲目时长 {格式化分秒(平均时长)}</span>
            </div>
          </div>

          {!是分轨模式 && 曲目.some((t) => 疑似杂质(t.title)) && (
            <div className="banner warn" style={{ marginBottom: 14 }}>
              曲名中发现疑似杂质信息（如「[80wusun.com]」来源后缀），可用 AI 辅助清理（结果需逐条确认）。
            </div>
          )}

          {(校验警告.length > 0 || 歌单.warnings.length > 0) && (
            <div className="card">
              <h2>⚠️ 校验与警告</h2>
              {校验警告.map((warning, i) => (
                <div key={`v-${i}`} className="banner warn" style={{ marginBottom: 8 }}>
                  {warning}
                </div>
              ))}
              {歌单.warnings.map((warning, i) => (
                <div key={`c-${i}`} className="banner warn" style={{ marginBottom: 8 }}>
                  {warning}
                </div>
              ))}
            </div>
          )}
        </>
      )}

      {显示参数弹窗 && (
        <分轨参数弹窗
          初始参数={分轨参数}
          onCancel={() => 显示参数弹窗set(false)}
          onApply={(参数) => {
            显示参数弹窗set(false);
            分轨参数set(参数);
            void 发起分轨(参数);
          }}
        />
      )}

      {AI弹窗场景 && 项目 && (
        <AI曲目建议弹窗
          场景={AI弹窗场景}
          payload={
            AI弹窗场景 === "track-infer"
              ? {
                  // 文件名解析优先（抓轨命名含歌手/专辑/年份），歌单字段兜底。
                  artist:
                    歌单?.artist ??
                    (项目.audioPath || 项目.cuePath
                      ? 解析素材信息(文件名((项目.audioPath ?? 项目.cuePath)!)).artist
                      : undefined) ??
                    "",
                  album:
                    歌单?.albumTitle ??
                    (项目.audioPath || 项目.cuePath
                      ? 解析素材信息(文件名((项目.audioPath ?? 项目.cuePath)!)).album
                      : undefined) ??
                    项目.title,
                  year:
                    项目.audioPath || 项目.cuePath
                      ? 解析素材信息(文件名((项目.audioPath ?? 项目.cuePath)!)).year
                      : undefined,
                  fileName: 项目.audioPath ? 文件名(项目.audioPath) : undefined,
                  trackStartsSec: 曲目.map((t) => t.startSec),
                  // track-infer 固定开启联网搜索（后端按场景声明 DeepSeek 工具）；
                  // 此处仅用于弹窗"发送内容"展示。
                  webSearch: true,
                }
              : {
                  titles: 曲目.map((t) => ({ id: t.id, title: t.title })),
                }
          }
          onCancel={() => AI弹窗场景set(null)}
          onApply={AI弹窗场景 === "track-infer" ? 应用推断建议 : 应用清理建议}
        />
      )}
    </div>
  );
}

function 来源名(source: TrackSource): string {
  switch (source) {
    case "cue":
      return "CUE";
    case "silence":
      return "分轨";
    case "llm":
      return "AI";
    default:
      return "手动";
  }
}

function 文件名(path: string): string {
  return path.split("/").pop() ?? path;
}

/** 曲名是否疑似含来源杂质（网站后缀/论坛括注等），决定是否显示「AI 清理」入口。 */
function 疑似杂质(标题: string): boolean {
  return /\[[^\]]*\.(com|cn|net|org|cc|xyz|top|me)\]/i.test(标题) || /【[^】]{2,}】/.test(标题);
}

/** 从进度消息「已分析 123 秒，发现 7 个切分点」中提取切分点数。 */
function 从进度消息取切分点(message: string | null | undefined): number {
  if (!message) return 0;
  const 匹配 = message.match(/发现 (\d+) 个切分点/);
  return 匹配 ? Number(匹配[1]) : 0;
}
