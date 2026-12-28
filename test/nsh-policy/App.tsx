import { host, mount, Text, View } from "nsh";
async function probe() {
  try { await host.call("probe.denied"); await host.call("probe.report", { denied: false }); }
  catch (_) { await host.call("probe.report", { denied: true }); }
}
mount(() => { void probe(); return <View><Text>Isolated policy test</Text></View>; });
