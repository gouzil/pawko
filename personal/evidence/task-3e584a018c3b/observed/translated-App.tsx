import { mount, signal, host, Text, View } from "nsh";
import { Slider, NumberInput } from "nsh/base";

const plan = {"title":"\u65c5\u884c\u5206\u8d26","total_cents":30000,"members":[{"id":"adult1","name":"\u6210\u4ebaA","weight":10},{"id":"adult2","name":"\u6210\u4ebaB","weight":10},{"id":"child","name":"\u513f\u7ae5","weight":10}],"layout":[{"kind":"total","index":0,"bar":false},{"kind":"member","index":0,"bar":true},{"kind":"member","index":1,"bar":true},{"kind":"member","index":2,"bar":true}]};
const total = signal(plan.total_cents);
const weights = signal(plan.members.map(m => m.weight));
const ready = signal(false), error = signal("");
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
function App() { return <View style={{padding:20,gap:8,width:340}}>
  <Text>{plan.title}</Text><Text>{error() || (ready() ? "Ready" : "Loading")}</Text>
  <Slider accessibilityLabel="Equal weights" value={weights()[0]} min={1} max={10} step={1} disabled={!ready()} onChange={({value})=>{ if(typeof value === "number" && Number.isInteger(value) && value>=1 && value<=10) update({total:total(),ids,weights:weights().map(()=>value)}); }} trackClass="h-8 justify-center px-[10px]" indicatorClass="h-2 rounded-full" thumbStyle={{width:20,height:20,backgroundColor:"#777777"}} style={{width:280,height:32}} />
  <Text>{`Total ${(total()/100).toFixed(2)}`}</Text>
  <NumberInput accessibilityLabel="Total" value={total()/100} min={0.01} max={10000} step={1} disabled={!ready()} onChange={({value})=>updateTotal(value)} inputStyle={{fontSize:16,color:"#111111"}} style={{width:200,height:40}} />
  <Text>{`${plan.members[0].name} ${(amounts()[0]/100).toFixed(2)}`}</Text>
  <Slider accessibilityLabel={`${plan.members[0].name} weight`} value={weights()[0]} min={1} max={10} step={1} disabled={!ready()} onChange={({value})=>updateWeight(0,value)} trackClass="h-8 justify-center px-[10px]" indicatorClass="h-2 rounded-full" thumbStyle={{width:20,height:20,backgroundColor:"#777777"}} style={{width:280,height:32}} />
  <View accessibilityLabel={`${plan.members[0].name} graph`} style={{height:8,width:amounts()[0]/total()*280,backgroundColor:"#208050"}} />
  <Text>{`${plan.members[1].name} ${(amounts()[1]/100).toFixed(2)}`}</Text>
  <Slider accessibilityLabel={`${plan.members[1].name} weight`} value={weights()[1]} min={1} max={10} step={1} disabled={!ready()} onChange={({value})=>updateWeight(1,value)} trackClass="h-8 justify-center px-[10px]" indicatorClass="h-2 rounded-full" thumbStyle={{width:20,height:20,backgroundColor:"#777777"}} style={{width:280,height:32}} />
  <View accessibilityLabel={`${plan.members[1].name} graph`} style={{height:8,width:amounts()[1]/total()*280,backgroundColor:"#208050"}} />
  <Text>{`${plan.members[2].name} ${(amounts()[2]/100).toFixed(2)}`}</Text>
  <Slider accessibilityLabel={`${plan.members[2].name} weight`} value={weights()[2]} min={1} max={10} step={1} disabled={!ready()} onChange={({value})=>updateWeight(2,value)} trackClass="h-8 justify-center px-[10px]" indicatorClass="h-2 rounded-full" thumbStyle={{width:20,height:20,backgroundColor:"#777777"}} style={{width:280,height:32}} />
  <View accessibilityLabel={`${plan.members[2].name} graph`} style={{height:8,width:amounts()[2]/total()*280,backgroundColor:"#208050"}} />
</View>; }
mount(App);
