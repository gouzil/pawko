import { mount, nativeComponent, signal, Text, View } from "nsh";

// Only the test shell can request a local rename or approve the queued revision.
const Page = nativeComponent<{ action: string }, { caption: string }>(
  "test.mini-app", { props: ["action"], events: ["caption"] });
const caption = signal("");
const action = signal("");
mount(() => (
  <View style={{ flex: 1, paddingTop: 32 }}>
    <View style={{ height: 48, flexDirection: "row", alignItems: "center", justifyContent: "space-evenly" }}>
      <Text>{() => caption()}</Text>
      <View style={{ height: 44, justifyContent: "center" }} onPress={() => action.set("rename")}><Text>RENAME</Text></View>
      <View style={{ height: 44, justifyContent: "center" }} onPress={() => action.set("queue")}><Text>QUEUE</Text></View>
      <View style={{ height: 44, justifyContent: "center" }} onPress={() => action.set("resume")}><Text>RESUME</Text></View>
      <View style={{ height: 44, justifyContent: "center" }} onPress={() => action.set("enable")}><Text>APPROVE</Text></View>
    </View>
    <Page action={action()} onCaption={name => caption.set(name)} style={{ height: 550 }} />
  </View>
));
