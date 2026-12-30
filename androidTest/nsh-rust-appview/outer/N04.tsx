import { mount, nativeComponent, signal, Text, View } from "nsh";

const Page = nativeComponent<{ action: string }, { caption: string }>(
  "test.mini-app", { props: ["action"], events: ["caption"] });
const notice = signal("");
const action = signal("");
mount(() => (
  <View style={{ flex: 1, paddingTop: 32 }}>
    <View style={{ height: 48, flexDirection: "row", alignItems: "center", justifyContent: "space-evenly" }}>
      <View style={{ height: 44, justifyContent: "center" }} onPress={() => action.set("config")}><Text>检查授权配置</Text></View>
      <View style={{ height: 44, justifyContent: "center" }} onPress={() => action.set("preview")}><Text>预览增权候选</Text></View>
    </View>
    <Text>{() => notice()}</Text>
    <Page action={action()} onCaption={caption => notice.set(caption)} style={{ height: 550 }} />
  </View>
));
