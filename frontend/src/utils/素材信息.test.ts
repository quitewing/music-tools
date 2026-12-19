/**
 * 素材文件名解析测试（T2.4 改进）。运行：npm test
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { 解析素材信息 } from "./素材信息";

test("验收素材文件名：歌手/专辑/年份全解析", () => {
  const 信息 = 解析素材信息("童安格.-.[梦开始的地方](1989)[WAV].wav");
  assert.equal(信息.artist, "童安格");
  assert.equal(信息.album, "梦开始的地方");
  assert.equal(信息.year, "1989");
});

test("常见命名：歌手 - 专辑 (年份).flac", () => {
  const 信息 = 解析素材信息("周杰伦 - 叶惠美 (2003).flac");
  assert.equal(信息.artist, "周杰伦");
  assert.equal(信息.album, "叶惠美");
  assert.equal(信息.year, "2003");
});

test("无年份无分隔：按分隔符拆分（连字符视为歌手-专辑分隔）", () => {
  const 信息 = 解析素材信息("demo-album.wav");
  assert.equal(信息.artist, "demo");
  assert.equal(信息.album, "album");
  assert.equal(信息.year, undefined);
});

test("无分隔无括号：整体当歌手", () => {
  const 信息 = 解析素材信息("我的专辑录音.wav");
  assert.equal(信息.artist, "我的专辑录音");
  assert.equal(信息.album, undefined);
});

test("仅方括号专辑名", () => {
  const 信息 = 解析素材信息("[梦开始的地方].wav");
  assert.equal(信息.album, "梦开始的地方");
});

test("CUE 文件名同样可解析", () => {
  const 信息 = 解析素材信息("童安格.-.[梦开始的地方](1989)[WAV].cue");
  assert.equal(信息.artist, "童安格");
  assert.equal(信息.year, "1989");
});

test("空字符串不报错", () => {
  const 信息 = 解析素材信息("");
  assert.equal(信息.artist, undefined);
  assert.equal(信息.album, undefined);
  assert.equal(信息.year, undefined);
});
