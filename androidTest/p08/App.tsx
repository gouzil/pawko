import { mount, nativeComponent, signal, Text, View } from "nsh";

const Host = nativeComponent<{ action: string }, { state: string }>(
  "test.p08", { props: ["action"], events: ["state"] });
const action = signal("");
const stage = signal("start");
const details = signal("");
const summary = signal("");
const status = signal("请先检查执行位置和所需素材");
const choice = (title: string, command: string, ...phases: string[]) => (
  <View style={{ height: 54, alignItems: "center", justifyContent: "center" }}
        onPress={() => {
          if (phases.includes(stage())) {
            stage.set("busy");
            action.set(command);
          }
        }}>
    <Text>{() => phases.includes(stage()) ? title : ""}</Text>
  </View>
);
mount(() => (
  <View style={{ flex: 1, paddingTop: 70, paddingHorizontal: 20 }}>
    <Text>画册导出 · 隔离测试</Text>
    <View style={{ height: 100, justifyContent: "center" }}>
      <Text>{() => details()}</Text>
      <Text>{() => summary()}</Text>
      <Text>{() => status()}</Text>
      <Text>{() => ["review", "writer", "resume"].includes(stage()) ? "Mac 导出结果待核实" : ""}</Text>
    </View>
    {choice("查看执行位置", "inspect", "start")}
    {choice("拒绝在 Mac 执行", "decline", "location")}
    {choice("仅同意在 Mac 执行", "location", "location")}
    {choice("拒绝传送", "deny", "offer")}
    {choice("允许一次并模拟撤权", "revoked", "offer")}
    {choice("允许仅发送这两张", "send", "offer")}
    {choice("切换到日期优先", "agent", "review")}
    {choice("回执未到，切换为日期优先", "recovery", "writer")}
    {choice("回执未到，切换为优先级调度", "scheduler", "changed")}
    {choice("仅核对结果", "recover", "review", "writer", "resume")}
    <Host action={action()} onState={raw => {
      const next = JSON.parse(raw);
      if (next.details) details.set(next.details);
      if (next.summary) summary.set(next.summary);
      action.set("");
      status.set(next.status);
      stage.set(next.stage);
    }} style={{ height: 1 }} />
  </View>
));
