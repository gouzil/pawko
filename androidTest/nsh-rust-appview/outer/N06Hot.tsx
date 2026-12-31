import { mount, nativeComponent, signal, Text, View } from "nsh";

const Page = nativeComponent<{ action: string }, { caption: string }>(
  "test.mini-app", { props: ["action"], events: ["caption"] });
const notice = signal("");
const action = signal("");
const button = (label: string, key: string) => (
  <View style={{ flex: 1, height: 32, justifyContent: "center", alignItems: "center" }}
        onPress={() => action.set(key)}><Text>{label}</Text></View>
);
mount(() => (
  <View style={{ flex: 1, paddingTop: 24 }}>
    <View style={{ height: 32, flexDirection: "row" }}>
      {button("预览新版", "hot-preview")}{button("保留下一更新", "hot-arm")}{button("交付在途更新", "hot-deliver")}
    </View>
    <View style={{ height: 32, flexDirection: "row" }}>
      {button("吊销候选", "hot-next")}{button("吊销当前页", "hot-current")}{button("复核运行结果", "hot-audit")}
    </View>
    <View style={{ height: 32, flexDirection: "row" }}>
      {button("查看重开状态", "status")}<Text>{() => notice()}</Text>
    </View>
    <Page action={action()} onCaption={caption => notice.set(caption)} style={{ height: 530 }} />
  </View>
));
