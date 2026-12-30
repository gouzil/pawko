import { mount, nativeComponent, signal, Text, View } from "nsh";

const Page = nativeComponent<{ action: string }, { caption: string }>(
  "test.mini-app", { props: ["action"], events: ["caption"] });
const action = signal("");
const notice = signal("对话首发 · 测试安装");
const button = (label: string, value: string) => (
  <View style={{ flex: 1, height: 30, justifyContent: "center", alignItems: "center" }}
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
      {button("保留下一更新", "hot-arm")}{button("停用分账应用", "manage-disable")}{button("交付在途更新", "manage-deliver")}
    </View>
    <View style={{ flexDirection: "row" }}>
      {button("查看应用状态", "manage-status")}{button("重新启用分账应用", "manage-reenable")}
    </View>
    <View style={{ flexDirection: "row" }}>
      {button("模拟授权并打开分账页", "manage-authorize")}{button("吊销当前包", "manage-revoke")}
    </View>
    <Text>停用将停止该应用的分账调用，保留本机草稿和安装版本</Text>
    <Text>{() => notice()}</Text>
    <Page action={action()} onCaption={caption => notice.set(caption)} style={{ height: 520 }} />
  </View>
));
