import { mount, nativeComponent, signal, Text, View } from "nsh";

const Host = nativeComponent<{ action: string }, { state: string }>(
  "test.p08", { props: ["action"], events: ["state"] });
const action = signal("");
const stage = signal("start");
const details = signal("");
const status = signal("请先检查执行位置和所需素材");
const choice = (title: string, command: string, phase: string) => (
  <View style={{ height: 54, alignItems: "center", justifyContent: "center" }}
        onPress={() => {
          if (stage() === phase) {
            stage.set("busy");
            action.set(command);
          }
        }}>
    <Text>{() => stage() === phase ? title : ""}</Text>
  </View>
);
mount(() => (
  <View style={{ flex: 1, paddingTop: 70, paddingHorizontal: 20 }}>
    <Text>画册导出 · 隔离测试</Text>
    <View style={{ height: 100, justifyContent: "center" }}>
      <Text>{() => details()}</Text>
      <Text>{() => status()}</Text>
    </View>
    {choice("查看执行位置", "inspect", "start")}
    {choice("拒绝传送", "deny", "offer")}
    {choice("允许一次并模拟撤权", "revoked", "offer")}
    {choice("允许仅发送这两张", "send", "offer")}
    {choice("仅核对结果", "recover", "review")}
    <Host action={action()} onState={raw => {
      const next = JSON.parse(raw);
      if (next.details) details.set(next.details);
      status.set(next.status);
      stage.set(next.stage);
    }} style={{ height: 1 }} />
  </View>
));
