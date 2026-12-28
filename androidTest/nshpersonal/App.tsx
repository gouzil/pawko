import { host, mount, signal, Text, View } from "nsh";
function App() {
  const status = signal("Ready");
  return <View style={{padding: 20, gap: 16}}>
    <Text>{status()}</Text>
    <View role="button" accessibilityLabel="Send test request" style={{width:220,padding:12,backgroundColor:"#dddddd"}} onPress={() => {
      void host.call("fixture.write", {}).then(() => status.set("Applied")).catch(() => status.set("Denied"));
    }}><Text>Send test request</Text></View>
  </View>;
}
mount(App);
