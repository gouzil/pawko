// Test-only TS port of personal/split.rs: integer cents and largest remainders.
export function split(total: number, weights: number[]): number[] {
  const sum = weights.reduce((a, b) => a + b, 0);
  if (!Number.isSafeInteger(total) || total < 0 || total > 1000000 || weights.length !== 3 ||
      weights.some(w => !Number.isInteger(w) || w < 1 || w > 10)) throw new Error("invalid fixture input");
  const shares = weights.map(w => Math.floor(total * w / sum));
  const order = weights.map((w, i) => ({ i, remainder: (total * w) % sum }))
    .sort((a, b) => b.remainder - a.remainder || a.i - b.i);
  let left = total - shares.reduce((a, b) => a + b, 0);
  for (const item of order) { if (!left) break; shares[item.i]++; left--; }
  return shares;
}
