/** A size as Windows and Steam write it, so it is the number the owner sees there: 1 KB is 1024 bytes. */
export function formatBytes(n: number | null): string {
  if (n === null) return "unknown";
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  let value = n;
  let i = 0;
  // What would print with four digits counts as the next unit up.
  while (value >= 999.5 && i < units.length - 1) {
    value /= 1024;
    i += 1;
  }
  return `${i === 0 ? value : value.toFixed(value < 10 ? 1 : 0)} ${units[i]}`;
}
