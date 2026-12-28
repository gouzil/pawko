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
function apply(result: any) {
  if (!result || !result.inputs || !Array.isArray(result.amounts) || result.amounts.length !== ids.length) throw new Error("invalid host receipt");
  total.set(result.inputs.total); weights.set(result.inputs.weights); amounts.set(result.amounts);
}
async function open() {
  try { apply(await host.call("pawko.split.open", request())); ready.set(true); }
  catch { error.set("Open denied"); }
}
async function update(value: {total:number,ids:string[],weights:number[]}) {
  if (!ready()) return;
  ready.set(false);
  try { apply(await host.call("pawko.split.update", value)); }
  catch { error.set("Update denied"); return; }
  ready.set(true);
}
function updateWeight(i:number, value:number | [number,number]) {
  if (!ready() || typeof value !== "number" || !Number.isInteger(value) || value<1 || value>10) return;
  const next=weights().slice(); next[i]=value; void update({total:total(),ids,weights:next});
}
function updateTotal(value:number | null) {
  if (!ready() || value===null || !Number.isFinite(value)) return;
  const cents=Math.round(value*100); if(cents<1 || cents>1000000) return;
  void update({total:cents,ids,weights:weights().slice()});
}
void open();
''' + s[end:]
    return s
