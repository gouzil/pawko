import { mount, nativeComponent, signal, Text, View } from "nsh";

const Page = nativeComponent<{ action: string }, { caption: string }>(
  "test.mini-app", { props: ["action"], events: ["caption"] });
const notice = signal("");
const action = signal("");
const button = (label: string, key: string) => (
  <View style={{ flex: 1, height: 36, justifyContent: "center", alignItems: "center" }}
        onPress={() => action.set(key)}><Text>{label}</Text></View>
);
mount(() => (
  <View style={{ flex: 1, paddingTop: 32 }}>
    <View style={{ height: 36, flexDirection: "row" }}>
      {button("内容不符", "content")}
      {button("版本不兼容", "version")}
      {button("新增权限", "expanded")}
    </View>
    <View style={{ height: 36, flexDirection: "row" }}>
      {button("仅候选吊销", "next")}
      {button("安排双吊销", "both")}
      {button("查看重开状态", "status")}
    </View>
    <Text>{() => notice()}</Text>
    <Page action={action()} onCaption={caption => notice.set(caption)} style={{ height: 550 }} />
  </View>
));
