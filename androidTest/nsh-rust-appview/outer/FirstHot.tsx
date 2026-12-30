import { mount, nativeComponent, signal, Text, View } from "nsh";

const Page = nativeComponent<{ action: string }, { caption: string }>(
  "test.mini-app", { props: ["action"], events: ["caption"] });
const action = signal("");
const notice = signal("对话首发 · 测试安装");
const mode: string = "__UPGRADE_HOT_MODE__";
const button = (label: string, value: string) => (
  <View style={{ flex: 1, height: 28, justifyContent: "center", alignItems: "center" }}
        onPress={() => action.set(value)}><Text>{label}</Text></View>
);
mount(() => (
  <View style={{ flex: 1, paddingTop: 22 }}>
    <View style={{ flexDirection: "row" }}>
      {button("初始化测试信任", "init")}{button("领取对话构建", "claim")}{button("批准首版", "approve")}
    </View>
    <View style={{ flexDirection: "row" }}>
      {button("确认并启用首版", "confirm")}{button("批准改版", "revise")}{button("启用改版", "enable")}
    </View>
    <View style={{ flexDirection: "row" }}>
      {button("保留下一更新", "hot-arm")}
      {mode.endsWith("-current") ? button("吊销当前新版", "hot-current") : button("吊销首版", "hot-next")}
      {button("交付在途更新", "hot-deliver")}
    </View>
    <View style={{ flexDirection: "row" }}>
      {button("复核运行结果", "hot-audit")}{button("查看重开状态", "status")}
      <Text>{() => notice()}</Text>
    </View>
    <Page action={action()} onCaption={caption => notice.set(caption)} style={{ height: 540 }} />
  </View>
));
