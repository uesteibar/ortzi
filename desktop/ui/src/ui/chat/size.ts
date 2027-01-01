const UNITS = ['B', 'KB', 'MB'];

export function sizeText(bytes: number) {
  let size = bytes;
  let unit = 0;
  for (; size >= 1024 && unit < UNITS.length - 1; unit++) size /= 1024;
  return `${unit < 2 ? Math.round(size) : Number(size.toFixed(1))} ${UNITS[unit]}`;
}
