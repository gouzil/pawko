"""Compile the experimental typed plan, not a product component whitelist.

Only the explicitly validated experimental plan is accepted. Unsupported
requests fail; this module never claims to support arbitrary personal apps.
"""
import json
import sys
from plan_probe import validate


def compile_plan(plan):
    plan = validate(plan)
    data = json.dumps(plan, ensure_ascii=True, separators=(",", ":"))
    lines = [
        'import { mount, signal, Storage, Text, View } from "nsh";',
        'import { Slider, NumberInput } from "nsh/base";',
        'import { split, validStored } from "./plan_runtime";',
        f'const plan = {data};',
        'const total = signal(plan.total_cents);',
        'const weights = signal(plan.members.map(m => m.weight));',
        'const ready = signal(false), error = signal("");',
        'const key = "synthetic-plan-inputs-v1";',
        'const amounts = () => split(total(), weights());',
        'async function save() { await Storage.setItem(key, JSON.stringify({total:total(), ids:plan.members.map(m=>m.id), weights:weights()})); }',
        'Storage.getItem(key).then(raw => {',
        '  if (raw) { const saved = JSON.parse(raw); if (!validStored(saved,plan.members.map(m=>m.id))) throw new Error("saved inputs incompatible"); total.set(saved.total); weights.set(saved.weights); }',
        '  ready.set(true);',
        '}).catch(() => { error.set("Saved inputs unavailable"); });',
        'function updateWeight(i:number, value:number | [number,number]) {',
        '  if (!ready() || typeof value !== "number" || !Number.isInteger(value) || value<1 || value>10) return;',
        '  const next=weights().slice(); next[i]=value; weights.set(next); void save().catch(()=>error.set("Save failed"));',
        '}',
        'function updateTotal(value:number | null) {',
        '  if (!ready() || value===null || !Number.isFinite(value)) return;',
        '  const cents=Math.round(value*100); if(cents<1 || cents>1000000) return; total.set(cents); void save().catch(()=>error.set("Save failed"));',
        '}',
        'function App() { return <View style={{padding:20,gap:8,width:340}}>',
        '  <Text>{plan.title}</Text><Text>{error() || (ready() ? "Ready" : "Loading")}</Text>',
    ]
    for node in plan["layout"]:
        if node["kind"] == "total":
            lines.extend([
                '  <Text>{`Total ${(total()/100).toFixed(2)}`}</Text>',
                '  <NumberInput accessibilityLabel="Total" value={total()/100} min={0.01} max={10000} step={1} disabled={!ready()} onChange={({value})=>updateTotal(value)} inputStyle={{fontSize:16,color:"#111111"}} style={{width:200,height:40}} />',
            ])
        else:
            i = node["index"]
            lines.extend([
                f'  <Text>{{`${{plan.members[{i}].name}} ${{(amounts()[{i}]/100).toFixed(2)}}`}}</Text>',
                f'  <Slider accessibilityLabel={{`${{plan.members[{i}].name}} weight`}} value={{weights()[{i}]}} min={{1}} max={{10}} step={{1}} disabled={{!ready()}} onChange={{({{value}})=>updateWeight({i},value)}} trackClass="h-8 justify-center px-[10px]" indicatorClass="h-2 rounded-full" thumbStyle={{{{width:20,height:20,backgroundColor:"#777777"}}}} style={{{{width:280,height:32}}}} />',
            ])
            if node["bar"]:
                lines.append(f'  <View accessibilityLabel={{`${{plan.members[{i}].name}} graph`}} style={{{{height:8,width:amounts()[{i}]/total()*280,backgroundColor:"#208050"}}}} />')
    lines.extend(['</View>; }', 'mount(App);'])
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    with open(sys.argv[1], encoding="utf-8") as f: data = json.load(f)
    with open(sys.argv[2], "x", encoding="utf-8") as f: f.write(compile_plan(data))
