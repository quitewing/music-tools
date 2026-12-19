/** 秒 → "m:ss"（如 253 → "4:13"）。负数与 NaN 归零。 */
export function 格式化分秒(秒: number): string {
  if (!Number.isFinite(秒) || 秒 < 0) 秒 = 0;
  const total = Math.round(秒);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

/** 秒 → "h:mm:ss"（跨小时，如 3260 → "0:54:20"；不足一小时退化为 m:ss）。 */
export function 格式化时长(秒: number): string {
  if (!Number.isFinite(秒) || 秒 < 0) 秒 = 0;
  const total = Math.round(秒);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  return `${m}:${String(s).padStart(2, "0")}`;
}
