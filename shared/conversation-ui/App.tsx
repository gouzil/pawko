import { host, mount, Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";

type Session = { id: string; title: string };
type Snapshot = { generation: string; current: string; title: string; history: string; split?: string; sessions: Session[] };
function Conversation() {
  const state = signal<Snapshot | null>(null);
  const notice = signal("正在读取对话");
  let version = 0;
  async function refresh() {
    const turn = ++version;
    try {
      const value = await host.call("conversation.snapshot") as Snapshot | null;
      if (turn !== version) return;
      state.set(value); notice.set(value ? "" : "对话暂不可用");
    } catch (_) { if (turn === version) { state.set(null); notice.set("对话暂不可用"); } }
  }
  async function select(value: Snapshot, id: string) {
    try { await host.call("conversation.select", { generation: value.generation, id }); }
    catch (_) { notice.set("会话已变化，请重新选择"); void refresh(); }
  }
  host.on("conversation.changed", () => { void refresh(); });
  void refresh();
  return <View class="flex-1 gap-3 p-3 bg-background">
    <Text>{notice()}</Text>
    <If when={state()}>{(value) => <View class="gap-3">
      <Text class="text-xl font-semibold">{value().title}</Text>
      <Text>语音属于主对话</Text>
      <View class="flex-row flex-wrap gap-2">
        <Each of={value().sessions}>{(session) =>
          <Button accessibilityLabel={`会话 ${session().title}`} selected={session().id === value().current}
            onPress={() => select(value(), session().id)}
            class="group rounded-full border border-border bg-secondary px-3 py-1 hover:bg-hover active:bg-sel selected:border-hot selected:bg-sel disabled:opacity-50">
            <Text class="text-[12px] text-foreground group-selected:text-hot">{session().title}</Text>
          </Button>}
        </Each>
      </View>
      <If when={value().split}>{(source) =>
        <Button accessibilityLabel="从最后一句拆出任务" onPress={() => select(value(), "@" + source())}
          class="self-start rounded-full border border-border bg-secondary px-3 py-1 hover:bg-hover active:bg-sel">
          <Text class="text-[12px] text-foreground">从最后一句拆出任务</Text>
        </Button>}
      </If>
      <Scroll style={{ height: 240 }}><Text accessibilityLabel="对话历史">{value().history || "暂无对话"}</Text></Scroll>
    </View>}</If>
  </View>;
}
mount(Conversation);
