import { mount, nativeComponent, signal, Text, View } from "nsh";

const Host = nativeComponent<{ action: string }, { state: string }>(
  "test.p06", { props: ["action"], events: ["state"] });
const state = signal("查看本机相册与另存状态");
const action = signal("");
const durable = "__N05_MODE__" === "durable";
let turn = 0;
const button = (label: string, op: string) => (
  <View style={{ height: 41, alignItems: "center", justifyContent: "center" }}
        onPress={() => action.set(++turn + "|n05-" + op)}>
    <Text>{label}</Text>
  </View>
);
mount(() => (
  <View style={{ flex: 1, paddingTop: 36, paddingHorizontal: 16 }}>
    <Text style={{ fontSize: 20 }}>相册另存 · 合成目录</Text>
    <Text>{() => state()}</Text>
    {button("预览合成相册", "preview")}
    {button("确认私有导出", "approve")}
    {button("执行私有导出", "export")}
    {button("预览正常目录", "positive")}
    {durable ? button("重绑另存核对视图", "bind") : button("预览受限目录", "revoked")}
    {button("模拟撤销目录许可", "revoke")}
    {button(durable ? "预览确认未落盘目录" : "预览迟到目录", "late")}
    {button("预览丢回执目录", "lost")}
    {button("提交到目录", "submit")}
    {button("核对原结果", "query")}
    {durable ? (
      <View style={{ flexDirection: "row", justifyContent: "space-around" }}>
        {button("模拟提供当前目录许可", "allow")}
        {button("核对不匹配证据", "mismatch")}
      </View>
    ) : button("模拟交付原回执", "deliver")}
    {button("查看状态", "status")}
    <Host action={action()} onState={raw => state.set(raw)} style={{ height: 1 }}/>
  </View>
));
