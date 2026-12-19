export function formatRatePct(rate: number | null | undefined, digits = 1): string {
  const v = typeof rate === 'number' && Number.isFinite(rate) ? rate : 0;
  const pct = Math.abs(v) <= 1.5 ? v * 100 : v;
  return `${pct.toFixed(digits)}%`;
}

export function formatSignedRatePct(delta: number | null | undefined, digits = 1): string {
  const v = typeof delta === 'number' && Number.isFinite(delta) ? delta : 0;
  const pct = Math.abs(v) <= 1.5 ? v * 100 : v;
  const normalized = Object.is(pct, -0) || Math.abs(pct) < 10 ** -(digits + 1) ? 0 : pct;
  const prefix = normalized >= 0 ? '+' : '';
  return `${prefix}${normalized.toFixed(digits)}%`;
}
