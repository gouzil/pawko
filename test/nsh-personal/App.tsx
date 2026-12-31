import { host, mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
const ids = ["alice", "bob", "child"];
function App() {
  const busy = signal(false);
  const status = signal("读取中");
  async function call(name: string, weights: number[]) {
    if (busy()) return;
    busy.set(true);
    try {
      const result = await host.call(name, { total: 30000, ids, weights });
      status.set(`测试金额 ${(result as any).amounts.join(",")}`);
      await host.call("probe.report", { ok: true, amounts: (result as any).amounts });
    } catch (_) {
      status.set("测试操作被拒绝");
      await host.call("probe.report", { ok: false });
    } finally { busy.set(false); }
  }
  void host.call("probe.defaults").then((value) => call("pawko.split.open", (value as any).weights));
  return <View><Text>{status()}</Text><Button accessibilityLabel="调整测试分账" disabled={busy()} onPress={() => call("pawko.split.update", [5, 5, 7])}><Text>调整测试分账</Text></Button><Button accessibilityLabel="保存另一组" disabled={busy()} onPress={() => call("pawko.split.update", [1, 1, 1])}><Text>保存另一组</Text></Button></View>;
}
mount(App);
