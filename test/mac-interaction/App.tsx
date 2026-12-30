import { host, mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
function TestInteraction() {
  const status = signal("direct 已生效");
  async function refresh() { status.set((await host.call("p06.status")) as string); }
  async function change() { status.set((await host.call("p06.switch")) as string); }
  const album = signal("");
  host.on("p06.album-changed", value => {
    album.set(["", "相册执行端 进行中", "相册执行端 暂停中", "相册执行端 已暂停"][value as number]);
  });
  void host.call("p06.album");
  host.on("p06.changed", () => { void refresh(); });
  void refresh();
  return <View class="flex-1 gap-4 p-5">
    <Text accessibilityLabel={status()}>{status()}</Text>
    <Button accessibilityLabel="切换交互方式" onPress={() => { void change(); }}><Text>切换交互方式</Text></Button>
    <Text accessibilityLabel={album()}>{album()}</Text>
    <Button disabled={album() !== "相册执行端 进行中"} accessibilityLabel="暂停相册" onPress={() => { void host.call("p06.pause-album"); }}><Text>暂停相册</Text></Button>
    <Button disabled={album() !== "相册执行端 已暂停"} accessibilityLabel="继续相册" onPress={() => { void host.call("p06.resume-album"); }}><Text>继续相册</Text></Button>
  </View>;
}
mount(TestInteraction);
