/**
 * 音频时间轴与切分点可视化（T2.2，参考原型 04）。
 * 红色横条为检测到的静音段，蓝色竖线为切分点（曲目边界）；
 * 点击切分点定位到对应曲目行（滚动 + 高亮）。
 */

import type { SilenceSegment, Track } from "../api/types";
import { 时间到坐标 } from "../utils/分轨";
import { 格式化时长 } from "../utils/时间";

interface 分轨时间轴Props {
  /** 音频总时长（秒），用于刻度与坐标换算 */
  总时长: number;
  /** 达标静音段（startSec/endSec） */
  静音段: SilenceSegment[];
  /** 当前曲目（起点即切分点；首曲起点 0 不画线） */
  曲目: Track[];
  /** 点击切分点：回调曲目序号（0 起始） */
   onSelect: (曲目序号: number) => void;
  /** 高亮的曲目序号（可选） */
  高亮序号?: number | null;
}

const 容器宽 = 1000; // viewBox 宽度（百分比布局，实际渲染自适应）

export default function 分轨时间轴({
  总时长,
  静音段,
  曲目,
  onSelect,
  高亮序号,
}: 分轨时间轴Props) {
  const 切分点 = 曲目.slice(1); // 首曲起点 0 不是切分点
  const 刻度数 = 6;
  const 刻度: number[] = [];
  for (let i = 0; i <= 刻度数; i++) 刻度.push((总时长 / 刻度数) * i);

  return (
    <div className="card" style={{ marginBottom: 16 }}>
      <h2>音频时间轴与切分点</h2>
      <div style={{ position: "relative", paddingTop: 8 }}>
        <svg
          viewBox={`0 0 ${容器宽} 64`}
          style={{ width: "100%", height: 64, display: "block" }}
          role="img"
          aria-label="音频时间轴"
        >
          {/* 底条 */}
          <rect x={0} y={26} width={容器宽} height={12} rx={3} fill="#e8e4dc" />
          {/* 静音段（红） */}
          {静音段.map((段, i) => {
            const x1 = 时间到坐标(段.startSec, 总时长, 容器宽);
            const x2 = 时间到坐标(段.endSec, 总时长, 容器宽);
            return (
              <rect
                key={`s-${i}`}
                x={x1}
                y={26}
                width={Math.max(x2 - x1, 2)}
                height={12}
                fill="#d9534f"
                opacity={0.75}
              >
                <title>{`静音段 ${格式化时长(段.startSec)}–${格式化时长(段.endSec)}`}</title>
              </rect>
            );
          })}
          {/* 切分点（蓝竖线，可点击） */}
          {切分点.map((track, i) => {
            const x = 时间到坐标(track.startSec, 总时长, 容器宽);
            const 序号 = i + 1;
            const 高亮 = 高亮序号 === 序号;
            return (
              <g
                key={`c-${track.id}`}
                style={{ cursor: "pointer" }}
                onClick={() => onSelect(序号)}
              >
                {/* 扩大点击区域 */}
                <rect x={x - 5} y={18} width={10} height={28} fill="transparent" />
                <line
                  x1={x}
                  y1={高亮 ? 14 : 18}
                  x2={x}
                  y2={高亮 ? 50 : 46}
                  stroke={高亮 ? "#1a73e8" : "#4a90d9"}
                  strokeWidth={高亮 ? 3 : 2}
                />
                <title>{`切分点 → 曲目 ${序号 + 1}《${track.title || "待补名"}》`}</title>
              </g>
            );
          })}
        </svg>
        {/* 时间刻度 */}
        <div style={{ position: "relative", height: 18, fontSize: 11 }} className="mono muted">
          {刻度.map((秒, i) => (
            <span
              key={i}
              style={{
                position: "absolute",
                left: `${(秒 / Math.max(总时长, 0.001)) * 100}%`,
                transform: i === 0 ? "none" : i === 刻度数 ? "translateX(-100%)" : "translateX(-50%)",
              }}
            >
              {格式化时长(秒)}
            </span>
          ))}
        </div>
      </div>
      <div className="muted" style={{ fontSize: 12, marginTop: 6 }}>
        红色为检测到的静音段（低于阈值且持续 ≥ 最短静音时长），蓝色竖线为切分点；点击切分点可定位到对应曲目行。
      </div>
    </div>
  );
}
