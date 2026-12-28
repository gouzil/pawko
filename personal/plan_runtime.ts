// Experimental generic TS port of the existing Rust integer-cents split rule.
export function split(total: number, weights: number[]): number[] {
  if (!Number.isSafeInteger(total) || total < 1 || total > 1000000 || weights.length < 1 || weights.length > 12 ||
      weights.some(w => !Number.isInteger(w) || w < 1 || w > 10)) throw new Error("invalid input");
  const sum = weights.reduce((a,b)=>a+b,0);
  const result = weights.map(w=>Math.floor(total*w/sum));
  const order = weights.map((w,i)=>({i,r:(total*w)%sum})).sort((a,b)=>b.r-a.r || a.i-b.i);
  let remaining=total-result.reduce((a,b)=>a+b,0);
  for (const row of order) { if (!remaining) break; result[row.i]++;remaining--; }
  return result;
}
export function validStored(value: any, ids: string[]): boolean {
  if (!value || !Array.isArray(value.ids) || JSON.stringify(value.ids)!==JSON.stringify(ids) || !Array.isArray(value.weights)) return false;
  try { split(value.total,value.weights); return value.weights.length===ids.length; } catch { return false; }
}
