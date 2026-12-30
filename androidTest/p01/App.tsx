import { mount, nativeComponent, signal, Text, View } from "nsh";

const Host = nativeComponent<{ action: string }, { state: string }>(
  "test.p01", {props: ["action"], events: ["state"]});
type Row = {id: string; title: string; deps: string; summary: string};
const rows = signal<Row[]>([]);
const hint = signal("请读取宿主清单");
const action = signal("");
let turn = 0;
const button = (text: string, op: string) => (
  <View style={{ flex: 1, height: 48, justifyContent: "center", alignItems: "center" }}
        onPress={() => action.set(++turn + "|" + op)}>
    <Text>{text}</Text>
  </View>
);
mount(() => (
  <View style={{flex: 1, paddingTop: 54, paddingHorizontal: 12}}>
    <Text style={{fontSize: 20}}>服务清单 · 仅查看与选择</Text>
    <Text>{() => hint()}</Text>
    <Text>album.export@1 · 远端模拟报告 · 选择不执行</Text>
    <Each of={rows()}>{(row) => (
      <View style={{height: 89, justifyContent: "center"}}
            onPress={() => action.set(++turn + "|choose:" + row().id)}>
        <Text>{row().title}</Text>
        <Text style={{fontSize: 13}}>{row().deps}</Text>
        <Text>{row().summary}</Text>
      </View>
    )}</Each>
    <View style={{flexDirection:"row",height:52}}>
      {button("读取清单", "refresh")}
      {button("观测本机", "probe")}
    </View>
    <View style={{flexDirection:"row",height:52}}>
      {button("启动观测对照", "activate")}
      {button("停止观测对照", "stop")}
    </View>
    <Host action={action()} onState={raw => {
      const next = JSON.parse(raw);
      rows.set(next.rows);
      hint.set(next.error ? "清单不可用" : "宿主快照 " + next.revision);
    }} style={{height:1}} />
  </View>
));
