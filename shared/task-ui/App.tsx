import { host, mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";

type Card = { id: string; title: string; group: string; body: string; actions: string[] };
type State = { generation: string; mode: "list" | "detail"; cards: Card[]; selected: number };
function Tasks() {
  const state = signal<State | null>(null);
  const notice = signal("正在读取任务");
  let turn = 0;
  async function refresh() {
    const current = ++turn;
    try {
      const result = await host.call("tasks.snapshot") as State | null;
      if (current !== turn) return;
      state.set(result); notice.set(result ? "" : "内容暂不可用");
    } catch (_) { if (current === turn) { state.set(null); notice.set("内容暂不可用"); } }
  }
  async function invoke(name: string, value: State, index: number, action?: number) {
    try { await host.call(name, { generation: value.generation, index, id: value.cards[index].id, action }); }
    catch (_) { notice.set("内容已变化，请重新选择"); void refresh(); }
  }
  host.on("tasks.changed", () => { void refresh(); });
  void refresh();
  return <View class="flex-1 gap-3 p-3 bg-background">
    <Text>{notice()}</Text>
    <If when={state()}>{(value) => <View class="gap-2">
      <If when={value().mode === "list"}>
        <Each of={value().cards}>{(card, index) => <View class="gap-1">
          <If when={card().group}><Text class="px-1 text-[12px] font-semibold text-muted-foreground">{card().group}</Text></If>
          <Button accessibilityLabel={`任务 ${card().title}`} selected={value().selected === index()}
            onPress={() => invoke("tasks.select", value(), index())}
            class="group w-full rounded-lg border border-border bg-secondary px-3 py-2 hover:bg-[#ffffff12] active:bg-[#ff99491f] selected:border-[#ffae72] selected:bg-[#ff99491f] disabled:opacity-50">
            <View class="w-full flex-row items-center justify-between gap-2">
              <Text class="text-[13px] font-semibold text-foreground group-selected:text-[#ffae72]">{card().title}</Text>
              <Text class="text-[16px] text-muted-foreground">›</Text>
            </View>
          </Button>
        </View>}</Each>
      </If>
      <If when={value().mode === "detail" && value().cards[value().selected]}>{(card) => <View class="gap-3">
        <Text class="text-xl font-semibold">{card().title}</Text>
        <Text>{card().body}</Text>
        <Each of={card().actions}>{(action, index) =>
          <Button accessibilityLabel={`操作 ${action()}`} onPress={() => invoke("tasks.action", value(), value().selected, index())}
            class="rounded-lg border border-border bg-secondary px-3 py-2 hover:bg-[#ffffff12] active:bg-[#ff99491f] disabled:opacity-50">
            <Text class="text-[13px] text-foreground">{action()}</Text>
          </Button>}
        </Each>
      </View>}</If>
    </View>}</If>
  </View>;
}
mount(Tasks);
