import { host, mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";

type Dep = { name: string; version: number };
type Entry = {
  id: string; label: string; package: string; capability: string; interface: number;
  package_version: string; source: string; location: string; location_kind: "local" | "remote";
  device: string; installed_locally: boolean; enabled: boolean; compatible: boolean;
  availability: "available" | "disabled" | "incompatible" | "remote";
  required: Dep[]; optional: Dep[]; selected: boolean; actual: boolean | null;
  status: string; status_label: string; observation: string;
};
type Lifecycle = { id: string; package: string; state: string; state_label: string; starts: number };
type Stats = { spawns: number; stops: number; grants: number; installs: number; dynamic_loads: number; reads: number; lifecycle_grants: number };
type Snapshot = {
  state: "present"; generation: string; view: string; view_label: string;
  observation_mode: string; entries: Entry[]; lifecycle: Lifecycle[]; stats: Stats;
};

function deps(list: Dep[]) {
  return list.length ? list.map((dep) => `${dep.name}@${dep.version}`).join("、") : "无";
}

function Services() {
  const current = signal<Snapshot | null>(null);
  const notice = signal("正在读取服务清单");
  let turn = 0;
  async function refresh() {
    const ticket = ++turn;
    try {
      const result = await host.call("services.snapshot") as Snapshot | null;
      if (ticket !== turn) return;
      if (!result || result.state !== "present") { current.set(null); notice.set("服务清单暂不可用"); return; }
      current.set(result); notice.set("");
    } catch (_) {
      if (ticket === turn) { current.set(null); notice.set("服务清单暂不可用"); }
    }
  }
  async function view(entry: Entry, generation: string) {
    try {
      const next = await host.call("services.view", { generation, id: entry.id }) as Snapshot | null;
      if (next && next.state === "present") { current.set(next); notice.set(""); }
      else { current.set(null); notice.set("服务清单暂不可用"); }
    } catch (_) {
      notice.set("服务清单已变化，请刷新"); void refresh();
    }
  }
  host.on("services.changed", () => { void refresh(); });
  void refresh();
  return <View class="flex-1 gap-3 p-3 bg-background">
    <Text class="text-xl font-semibold">可信服务清单</Text>
    <Text>{notice()}</Text>
    <If when={current()}>{(value) => <View class="gap-3">
      <Text>{`清单代次：${value().generation} · 观测来源：${value().observation_mode} · 当前查看：${value().view_label}`}</Text>
      <Each of={value().entries}>{(entry) => <View class="gap-1">
        <Button accessibilityLabel={`服务 ${entry().label}`} selected={value().view === entry().id}
          onPress={() => view(entry(), value().generation)}>
          <Text>{`${entry().label} · ${entry().status_label}`}</Text>
        </Button>
        <Text>{`${entry().label} 来源：${entry().source} 位置：${entry().location} 版本：${entry().package_version} 接口：${entry().interface}`}</Text>
        <Text>{`${entry().label} 依赖：必需 ${deps(entry().required)} 可选 ${deps(entry().optional)}`}</Text>
        <Text>{`${entry().label} 选择：${entry().selected ? "已选" : "未选"} 实际状态：${entry().status_label} 观测：${entry().observation} 本机安装：${entry().installed_locally ? "是" : "否"}`}</Text>
      </View>}</Each>
      <Text class="text-lg font-semibold">依赖生命周期</Text>
      <Each of={value().lifecycle}>{(item) => <Text>{`依赖组合 ${item().id}：${item().state_label} · 启动 ${item().starts}`}</Text>}</Each>
      <Text>{`服务统计 启动进程：${value().stats.spawns} 停止：${value().stats.stops} 授权：${value().stats.grants} 安装：${value().stats.installs} 动态加载：${value().stats.dynamic_loads}`}</Text>
    </View>}</If>
  </View>;
}
mount(Services);
