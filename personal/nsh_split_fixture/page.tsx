// Manually authored fixture, not an AI-generated or production page.
import { mount, signal, Storage, Text, View } from "nsh";
import { Slider } from "nsh/base";
import { split } from "./split";

export function start(revision: number) {
  const total = signal(30000);
  const a = signal(2), b = signal(2), child = signal(revision === 1 ? 2 : 1);
  const ready = signal(false);
  const key = "pawko-synthetic-split-v1";
  const weights = () => [a(), b(), child()];
  const amounts = () => split(total(), weights());
  async function save() { await Storage.setItem(key, JSON.stringify({total:total(), weights:weights()})); }
  Storage.getItem(key).then(value => {
    if (value) {
      const data = JSON.parse(value);
      split(data.total, data.weights);
      total.set(data.total); a.set(data.weights[0]); b.set(data.weights[1]); child.set(data.weights[2]);
    }
    ready.set(true);
  });
  function update(index: number, value: number) {
    [a,b,child][index].set(value);
    void save();
  }
  const fmt = (cents: number) => (cents / 100).toFixed(2);
  return () => <View style={{padding:20,gap:10,width:340}}>
    <Text>{`Fixture revision ${revision}`}</Text>
    <Text>{ready() ? `Total ${fmt(total())}` : "Loading"}</Text>
    <View role="button" accessibilityLabel="Add ten" onPress={() => { total.set(total() + 1000); void save(); }}><Text>Add ten</Text></View>
    <Text>{`Adult A ${fmt(amounts()[0])}`}</Text>
    <Slider accessibilityLabel="Adult A weight" value={a()} min={1} max={10} step={1} onChange={({value}) => update(0, value as number)} trackClass="h-8 justify-center px-[10px]" indicatorClass="h-2 rounded-full" thumbStyle={{width:20,height:20,backgroundColor:"#777777"}} style={{width:280,height:32}} />
    <View accessibilityLabel="Adult A graph" style={{height:8,width:amounts()[0] / total() * 280,backgroundColor:"#d02050"}} />
    <Text>{`Adult B ${fmt(amounts()[1])}`}</Text>
    <Slider accessibilityLabel="Adult B weight" value={b()} min={1} max={10} step={1} onChange={({value}) => update(1, value as number)} trackClass="h-8 justify-center px-[10px]" indicatorClass="h-2 rounded-full" thumbStyle={{width:20,height:20,backgroundColor:"#777777"}} style={{width:280,height:32}} />
    <View accessibilityLabel="Adult B graph" style={{height:8,width:amounts()[1] / total() * 280,backgroundColor:"#208050"}} />
    <Text>{`Child ${fmt(amounts()[2])}`}</Text>
    <Slider accessibilityLabel="Child weight" value={child()} min={1} max={10} step={1} onChange={({value}) => update(2, value as number)} trackClass="h-8 justify-center px-[10px]" indicatorClass="h-2 rounded-full" thumbStyle={{width:20,height:20,backgroundColor:"#777777"}} style={{width:280,height:32}} />
    <View accessibilityLabel="Child graph" style={{height:8,width:amounts()[2] / total() * 280,backgroundColor:"#2040a0"}} />
  </View>;
}
