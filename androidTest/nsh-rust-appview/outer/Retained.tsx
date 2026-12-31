import { mount, nativeComponent, signal, Text, View } from "nsh";

const Page = nativeComponent<{ action: string }, { caption: string }>(
  "test.mini-app", { props: ["action"], events: ["caption"] });
const action = signal("");
const notice = signal("对话首发 · 测试安装");
const confirming = signal(false);
const protectedMode = "__RETAINED_MODE__" === "protected";
const stopPreview = "__STOP_PREVIEW_MODE__" !== "off";
const replyLoss = "__REPLY_LOSS_MODE__" !== "off";
const detail = "卸载会移除分账应用的当前安装和运行权限，停止新调用。保留本机草稿、标题、信任下限和回执。重装须另行批准和授权。";
const button = (label: string, value: string) => (
  <View style={{ flex: 1, height: 28, justifyContent: "center", alignItems: "center" }}
        onPress={() => action.set(value)}><Text>{label}</Text></View>
);
mount(() => (
  <View style={{ flex: 1, paddingTop: 18 }}>
    {() => confirming() ? (
      <View style={{ flexDirection: "row" }}>
        {button("保留本机数据并卸载", "ret-remove")}{button("取消卸载", "ret-cancel")}
      </View>
    ) : null}
    {protectedMode && <View style={{ flexDirection: "row" }}>
      {button("初始化测试信任", "init")}{button("领取对话构建", "claim")}{button("批准首版", "approve")}
    </View>}
    {protectedMode && <View style={{ flexDirection: "row" }}>
      {button("确认并启用首版", "confirm")}{button("批准改版", "revise")}{button("启用改版", "enable")}
    </View>}
    <View style={{ flexDirection: "row" }}>
      {button("查看应用状态", "ret-status")}{button("查看分账应用卸载影响", "ret-preview")}
      {replyLoss && button("交付迟到管理回执", "ret-late-reply")}
    </View>
    <View style={{ flexDirection: "row" }}>
      {button("保留下一更新", "ret-arm")}{button("交付在途更新", "ret-deliver")}
      {button("重装分账应用", "ret-reinstall")}
    </View>
    <View style={{ flexDirection: "row" }}>
      {button("模拟批准原包重装", "ret-approve")}{button("模拟授权并打开分账页", "ret-authorize")}
    </View>
    {stopPreview && <View style={{ flexDirection: "row" }}>
      {button("预览联网候选", "expanded")}{button("停用分账应用", "ret-disable")}
    </View>}
    {!protectedMode && !stopPreview && <View style={{ flexDirection: "row" }}>
      {button("提交不同签名包", "ret-wrong")}
    </View>}
    {() => confirming() ? <Text>{detail}</Text> : null}
    <Text>{() => notice()}</Text>
    <Page action={action()} onCaption={caption => {
      confirming.set(caption.startsWith("已核对卸载影响"));
      notice.set(caption);
    }} style={{ height: 500 }} />
  </View>
));
