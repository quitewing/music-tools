/**
 * 从素材文件名解析歌手/专辑/年份（T2.4 改进：给 AI 推断提供更准确的线索）。
 * 命名惯例（抓轨软件常见）：`歌手.-.[专辑名](年份)[格式].扩展名`，
 * 也兼容 `歌手 - 专辑 (年份)` 等宽松形式；解析不出的字段为 undefined。
 */

export interface 素材信息 {
  artist?: string;
  album?: string;
  year?: string;
}

/** 清洗字段杂质：去掉首尾的 . - _ 与多余空格。 */
function 清洗(文本: string): string {
  return 文本.replace(/^[.\-_s]+|[.\-_s]+$/g, "").trim();
}

/**
 * 从文件名解析素材信息。
 * 例：`童安格.-.[梦开始的地方](1989)[WAV].wav`
 *   → { artist: "童安格", album: "梦开始的地方", year: "1989" }
 */
export function 解析素材信息(文件名: string): 素材信息 {
  // 去扩展名。
  let 名 = 文件名.replace(/\.[A-Za-z0-9]{1,5}$/, "");
  const 信息: 素材信息 = {};

  // 年份：任意位置的 (19xx) 或 [19xx] 或 （19xx）。
  const 年匹配 = 名.match(/[(\[（(]\s*((?:19|20)\d{2})\s*[\])）)]/);
  if (年匹配) {
    信息.year = 年匹配[1];
    名 = 名.replace(年匹配[0], " ");
  }

  // 格式标记：[WAV]/[FLAC]/[MP3] 等（全大写、纯字母）。
  名 = 名.replace(/[\[\(（]\s*[A-Za-z]{2,6}\s*[\]\)）]/g, " ");

  // 专辑名：优先 [方括号] 或 【】 内容。
  const 专辑匹配 = 名.match(/[\[【]\s*([^\]】]{1,80})\s*[\]】]/);
  if (专辑匹配) {
    const 专辑 = 清洗(专辑匹配[1]);
    if (专辑 !== "") 信息.album = 专辑;
  }

  // 歌手-专辑分隔：`.-.` / ` - ` / `-_` 等。
  const 分隔匹配 = 名.match(/^(.{1,40}?)\s*(?:\.[-―–—_]\.|[-―–—])\s*(.{1,80})$/);
  if (分隔匹配) {
    const 前 = 清洗(分隔匹配[1]);
    const 后 = 清洗(分隔匹配[2]);
    if (前 !== "" && 信息.artist === undefined) 信息.artist = 前;
    if (后 !== "" && 信息.album === undefined) {
      // 后半可能仍是 [专辑] 形式（上一步已替换掉括号内容时此处兜底）。
      信息.album = 后;
    }
  } else {
    // 无分隔符：剩余文本若不像专辑（专辑已由方括号取到），整体当歌手候选。
    const 剩余 = 清洗(名.replace(/[\[\]【】]/g, " "));
    if (剩余 !== "" && 信息.album === undefined && 信息.artist === undefined) {
      信息.artist = 剩余;
    }
  }

  // 清理占位（如 "(1989)" 被替换后的残留括号）。
  for (const 键 of ["artist", "album"] as const) {
    const 值 = 信息[键];
    if (值 !== undefined) {
      const 净 = 清洗(值.replace(/\s+/g, " "));
      if (净 === "") delete 信息[键];
      else 信息[键] = 净;
    }
  }
  return 信息;
}
