/**
 * 分轨纯逻辑测试（T2.2）：参数校验、时间轴坐标换算、分轨结果合并。
 * 运行：npm test（node:test + tsx）
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  校验分轨参数,
  参数合法,
  时间到坐标,
  合并分轨结果,
  默认分轨参数,
} from "./分轨";
import type { TrackListResult } from "../api/types";

/* ---------- 参数表单校验 ---------- */

test("默认参数全部合法", () => {
  assert.deepEqual(校验分轨参数(默认分轨参数), {});
  assert.equal(参数合法(校验分轨参数(默认分轨参数)), true);
});

test("阈值越界被拒绝", () => {
  const 错误 = 校验分轨参数({ ...默认分轨参数, thresholdDb: 0 });
  assert.match(错误.thresholdDb ?? "", /−100 到 −6/);
  const 错误2 = 校验分轨参数({ ...默认分轨参数, thresholdDb: -120 });
  assert.ok(错误2.thresholdDb);
});

test("最短静音/最短曲目越界被拒绝", () => {
  assert.ok(校验分轨参数({ ...默认分轨参数, minSilenceSec: 0.1 }).minSilenceSec);
  assert.ok(校验分轨参数({ ...默认分轨参数, minSilenceSec: 61 }).minSilenceSec);
  assert.ok(校验分轨参数({ ...默认分轨参数, minTrackSec: 0 }).minTrackSec);
  assert.ok(校验分轨参数({ ...默认分轨参数, minTrackSec: 601 }).minTrackSec);
});

test("非法数字（NaN）被拒绝", () => {
  const 错误 = 校验分轨参数({ ...默认分轨参数, thresholdDb: Number.NaN });
  assert.ok(错误.thresholdDb);
  assert.equal(参数合法(错误), false);
});

/* ---------- 时间轴坐标换算 ---------- */

test("时间到坐标：比例映射与边界钳制", () => {
  assert.equal(时间到坐标(0, 100, 1000), 0);
  assert.equal(时间到坐标(50, 100, 1000), 500);
  assert.equal(时间到坐标(100, 100, 1000), 1000);
  // 越界钳制
  assert.equal(时间到坐标(-5, 100, 1000), 0);
  assert.equal(时间到坐标(150, 100, 1000), 1000);
});

test("时间到坐标：总时长或容器宽为 0 时返回 0（不除零）", () => {
  assert.equal(时间到坐标(10, 0, 1000), 0);
  assert.equal(时间到坐标(10, 100, 0), 0);
});

/* ---------- 分轨结果合并（曲名按起点就近继承） ---------- */

function 造歌单(tracks: TrackListResult["tracks"], silence?: TrackListResult["silence"]): TrackListResult {
  return {
    tracks,
    totalDurationSec: tracks.reduce((sum, t) => sum + t.durationSec, 0),
    warnings: [],
    silence,
  };
}

test("合并分轨结果：±3s 内继承旧曲名与 A/B 面", () => {
  const 旧 = 造歌单([
    { id: "old-1", index: 1, title: "第一首", startSec: 0, durationSec: 100, source: "manual" },
    { id: "old-2", index: 2, title: "第二首", startSec: 100, durationSec: 120, side: "B", source: "manual" },
  ]);
  const 新 = 造歌单(
    [
      { id: "s-1", index: 1, title: "", startSec: 0.4, durationSec: 99.6, source: "silence" },
      { id: "s-2", index: 2, title: "", startSec: 100.2, durationSec: 120.3, source: "silence" },
    ],
    [{ startSec: 99.6, endSec: 100.2 }],
  );
  const 合并 = 合并分轨结果(旧, 新);
  assert.equal(合并.tracks[0].title, "第一首");
  assert.equal(合并.tracks[1].title, "第二首");
  assert.equal(合并.tracks[1].side, "B");
  assert.equal(合并.tracks[0].source, "silence");
  // 静音段与警告取新结果
  assert.deepEqual(合并.silence, [{ startSec: 99.6, endSec: 100.2 }]);
});

test("合并分轨结果：超出 ±3s 不继承（避免错配）", () => {
  const 旧 = 造歌单([
    { id: "old-1", index: 1, title: "第一首", startSec: 0, durationSec: 100, source: "manual" },
  ]);
  const 新 = 造歌单([
    { id: "s-1", index: 1, title: "", startSec: 5, durationSec: 95, source: "silence" },
  ]);
  const 合并 = 合并分轨结果(旧, 新);
  assert.equal(合并.tracks[0].title, "");
});

test("合并分轨结果：旧曲名为空白时不继承", () => {
  const 旧 = 造歌单([
    { id: "old-1", index: 1, title: "   ", startSec: 0, durationSec: 100, source: "manual" },
  ]);
  const 新 = 造歌单([
    { id: "s-1", index: 1, title: "", startSec: 0, durationSec: 100, source: "silence" },
  ]);
  const 合并 = 合并分轨结果(旧, 新);
  assert.equal(合并.tracks[0].title, "");
});

test("合并分轨结果：无旧歌单时原样返回", () => {
  const 新 = 造歌单([
    { id: "s-1", index: 1, title: "", startSec: 0, durationSec: 100, source: "silence" },
  ]);
  assert.equal(合并分轨结果(null, 新), 新);
});
