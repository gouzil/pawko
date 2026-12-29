import { host, mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
function TestInteraction() {
  const status = signal("direct 已生效");
  async function refresh() { status.set((await host.call("p06.status")) as string); }
  async function change() { status.set((await host.call("p06.switch")) as string); }
  host.on("p06.changed", () => { void refresh(); });
  void refresh();
  return <View class="flex-1 gap-4 p-5">
    <Text accessibilityLabel={status()}>{status()}</Text>
    <Button accessibilityLabel="切换交互方式" onPress={() => { void change(); }}><Text>切换交互方式</Text></Button>
  </View>;
}
mount(TestInteraction);
