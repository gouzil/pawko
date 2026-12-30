import { mount, nativeComponent, signal, Text, View } from "nsh";

const Page = nativeComponent<{ action: string }, { caption: string }>(
  "test.mini-app", { props: ["action"], events: ["caption"] });
const action = signal("");
const caption = signal("对话首发 · 恢复测试");
const button = (label: string, value: string) => (
  <View style={{ height: 34, justifyContent: "center", paddingHorizontal: 4 }}
        onPress={() => action.set(value)}><Text>{label}</Text></View>
);
mount(() => (
  <View style={{ flex: 1, paddingTop: 22 }}>
    <Text>{() => caption()}</Text>
    <View style={{ flexDirection: "row", justifyContent: "space-evenly" }}>
      {button("初始化测试信任", "init")}{button("领取对话构建", "claim")}
      {button("批准首版", "approve")}
    </View>
    <View style={{ flexDirection: "row", justifyContent: "space-evenly" }}>
      {button("核对批准回执", "inspect-approval")}{button("确认并启用首版", "confirm")}
      {button("启用并模拟丢回执", "confirm-interrupt")}
    </View>
    <View style={{ flexDirection: "row", justifyContent: "space-evenly" }}>
      {button("模拟回执暂不可查", "inspect-unknown")}{button("核对原启用回执", "inspect-activation")}
      {button("恢复原首版", "recover-activation")}
    </View>
    <Page action={action()} onCaption={value => caption.set(value)} style={{ height: 550 }} />
  </View>
));
