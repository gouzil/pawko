"""Compile a validated experimental model plan to host-mediated NSH TSX."""
from plan_compile import compile_plan


def compile_host_plan(plan):
    s=compile_plan(plan)
    s=s.replace('mount, signal, Storage, Text, View','mount, signal, host, Text, View')
    s=s.replace('import { split, validStored } from "./plan_runtime";','')
    start=s.index('const ready = signal(false)')
    end=s.index('function App()',start)
    s=s[:start]+'''const ready = signal(false), error = signal("");
const amounts = signal(plan.members.map(() => 0));
const ids = plan.members.map(m => m.id);
function request() { return {total:total(), ids, weights:weights()}; }
function validate(result: any) {
  if (!result || !result.inputs || !Array.isArray(result.amounts) || result.amounts.length !== ids.length) throw new Error("invalid host receipt");
}
function apply(result: any) {
  validate(result);
  total.set(result.inputs.total); weights.set(result.inputs.weights); amounts.set(result.amounts);
}
async function open() {
  try { const result = await host.call("pawko.split.open", request()); apply(result); confirmed = result; ready.set(true); }
  catch { error.set("Open denied"); }
}
type Input = {total:number,ids:string[],weights:number[]};
let pending: Input | null = null, busy = false, confirmed: any = null;
async function flush() {
  if (busy || !ready()) return;
  busy = true;
  while (pending && ready()) {
    const current: Input = pending; pending = null;
    try {
      const result = await host.call("pawko.split.update", current);
      validate(result);
      // Never replace a later local edit with an older in-flight receipt.
      if (pending) { confirmed = result; }
      else { apply(result); confirmed = result; }
    } catch {
      pending = null; ready.set(false);
      if (confirmed) apply(confirmed);
      error.set("Update denied"); break;
    }
  }
  busy = false;
}
function update(value: Input) {
  if (!ready()) return;
  total.set(value.total); weights.set(value.weights);
  pending = value; void flush();
}
function updateWeight(i:number, value:number | [number,number]) {
  if (!ready() || typeof value !== "number" || !Number.isInteger(value) || value<1 || value>10) return;
  const next=weights().slice(); next[i]=value; update({total:total(),ids,weights:next});
}
function updateTotal(value:number | null) {
  if (!ready() || value===null || !Number.isFinite(value)) return;
  const cents=Math.round(value*100); if(cents<1 || cents>1000000) return;
  update({total:cents,ids,weights:weights().slice()});
}
void open();
''' + s[end:]
    return s
