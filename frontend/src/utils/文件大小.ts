/** 文件大小格式化（字节 → 人类可读，中文单位）。 */
export function 格式化文件大小(字节: number): string {
  if (!Number.isFinite(字节) || 字节 < 0) return "—";
  if (字节 < 1024) return `${字节} B`;
  const 单位 = ["KB", "MB", "GB", "TB"];
  let 值 = 字节 / 1024;
  let i = 0;
  while (值 >= 1024 && i < 单位.length - 1) {
    值 /= 1024;
    i++;
  }
  return `${值.toFixed(值 >= 100 ? 0 : 值 >= 10 ? 1 : 2)} ${单位[i]}`;
}
