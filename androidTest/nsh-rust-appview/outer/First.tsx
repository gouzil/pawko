import { mount, nativeComponent, signal, Text, View } from "nsh";

const Page = nativeComponent<{ action: string }, { caption: string }>(
  "test.mini-app", { props: ["action"], events: ["caption"] });
const action = signal("");
const caption = signal("对话首发 · 测试安装");
const button = (label: string, value: string) => (
  <View style={{ height: 39, justifyContent: "center", paddingHorizontal: 4 }}
        onPress={() => action.set(value)}><Text>{label}</Text></View>
);
mount(() => (
  <View style={{ flex: 1, paddingTop: 28 }}>
    <Text>{() => caption()}</Text>
    <View style={{ flexDirection: "row", justifyContent: "space-evenly" }}>
      {button("初始化测试信任", "init")}{button("领取对话构建", "claim")}
    </View>
    <View style={{ flexDirection: "row", justifyContent: "space-evenly" }}>
      {button("批准首版", "approve")}{button("确认并启用首版", "confirm")}
      {button("批准改版", "revise")}{button("启用改版", "enable")}
    </View>
    <Page action={action()} onCaption={value => caption.set(value)} style={{ height: 550 }} />
  </View>
));
