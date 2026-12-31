"""Compile a validated experimental model plan to host-mediated NSH TSX."""
from plan_compile import compile_plan


def compile_host_plan(plan, *, travel=False, revision=False):
    s=compile_plan(plan)
    s = s.replace('mount, signal, Storage, Text, View', 'mount, signal, host, Text, View', 1)
    s = s.replace('import { split, validStored } from "./plan_runtime";', '', 1)
    start = s.index('\nconst ready = signal(false)') + 1
    end = s.index('\nfunction App()', start) + 1
    prelude, body = s[:start], s[end:]
    runtime = '''const ready = signal(false), error = signal("");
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
'''
    if not travel:
        return prelude + runtime + body

    runtime = 'const fixed = signal(0);\n' + runtime
    runtime = runtime.replace('return {total:total(), ids, weights:weights()}', 'return {total:total(), fixed:fixed(), ids, weights:weights()}')
    runtime = runtime.replace('type Input = {total:number,', 'type Input = {total:number,fixed:number,')
    runtime = runtime.replace('total.set(result.inputs.total);', 'total.set(result.inputs.total); fixed.set(result.inputs.fixed ?? 0);')
    runtime = runtime.replace('total.set(value.total);', 'total.set(value.total); fixed.set(value.fixed);')
    runtime = runtime.replace('update({total:total(),ids,weights:next});', 'update({...request(),weights:next});')
    runtime = runtime.replace('update({total:cents,ids,weights:weights().slice()});', 'if (cents >= fixed()) update({...request(),total:cents});')
    runtime = runtime.replace('void open();', '''function updateFare(value:number | null) {
  if (!ready() || value===null || !Number.isFinite(value)) return;
  const cents=Math.round(value*100);
  if (cents>=0 && cents<=total()) update({...request(),fixed:cents});
}
void open();
'''.rstrip())
    body = body.replace('  <Text>{`Total', '''  <Text>{`车费 ${(fixed()/100).toFixed(2)}`}</Text>
  <NumberInput accessibilityLabel="车费" value={fixed()/100} min={0} max={total()/100} step={1} disabled={!ready()} onChange={({value})=>updateFare(value)} inputStyle={{fontSize:16,color:"#111111"}} style={{width:200,height:40}} />
  <Text>{`Total''')
    if revision:
        prelude = prelude.replace('import { Slider, NumberInput }', 'import { Button, Slider, NumberInput }', 1)
        body = body.replace(
            '  <Text>{plan.title}</Text><Text>{error() || (ready() ? "Ready" : "Loading")}</Text>',
            '''  <Text>{plan.title}</Text><Text>{error() || (ready() ? "Ready" : "Loading")}</Text>
  <Button accessibilityLabel="应用新版分账比例" disabled={!ready()} onPress={()=>update({...request(),weights:plan.members.map(m=>m.weight)})}>应用新版分账比例</Button>''',
        )
    return prelude + runtime + body
