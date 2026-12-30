import { mount, nativeComponent, signal, Text, View } from "nsh";

const Host = nativeComponent<{ action: string }, { state: string }>(
  "test.p06", { props: ["action"], events: ["state"] });
const state = signal("查看本机相册与另存状态");
const action = signal("");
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
    {button("预览受限目录", "revoked")}
    {button("模拟撤销目录许可", "revoke")}
    {button("预览迟到目录", "late")}
    {button("预览丢回执目录", "lost")}
    {button("提交到目录", "submit")}
    {button("核对原结果", "query")}
    {button("模拟交付原回执", "deliver")}
    {button("查看状态", "status")}
    <Host action={action()} onState={raw => state.set(raw)} style={{ height: 1 }}/>
  </View>
));
