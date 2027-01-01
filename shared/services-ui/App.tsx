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
type Fault = { package: string; kind: string; label: string };
type Isolation = {
  selected: string; effective: string; blocked: boolean; gate_label: string; revision: number;
  faults: Fault[]; decisions_label: string; observation: string; recovery_label: string;
  attempts_label: string; exit_label: string; pending_task: string; pending_label: string;
  lease_token_label: string; lease_resubmit_label: string; service_ticket_label: string;
  old_callback_label: string; callback_count: number; peer_label: string; personal_label: string;
  authorized: boolean; starts: number; fallbacks: number; restores: number; spawns: number; stops: number;
};
type Stats = { spawns: number; stops: number; grants: number; installs: number; dynamic_loads: number; reads: number; lifecycle_grants: number };
type Snapshot = {
  state: "present"; generation: string; view: string; view_label: string;
  observation_mode: string; entries: Entry[]; lifecycle: Lifecycle[]; stats: Stats;
  isolation?: Isolation;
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
  async function control(action: string, generation: string) {
    try {
      const next = await host.call("services.control", { generation, action }) as Snapshot | null;
      if (next && next.state === "present") { current.set(next); notice.set(""); }
      else { notice.set("故障操作已失效"); }
    } catch (_) {
      notice.set("故障操作已失效");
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
      <If when={value().isolation}>{(iso) => <View class="gap-2">
        <Text class="text-lg font-semibold">故障隔离与恢复</Text>
        <Text>{`故障定位 选中：${iso().selected} · 生效：${iso().effective} · 阻塞：${iso().blocked ? "是" : "否"} · 门禁：${iso().gate_label} · 修订：${iso().revision} · 授权：${iso().authorized ? "已授权" : "未授权"}`}</Text>
        <Text>{`故障项：${iso().decisions_label}`}</Text>
        <Text>{`观测：${iso().observation} · 最近退出：${iso().exit_label} · 恢复状态：${iso().recovery_label} · 尝试：${iso().attempts_label} · 启动：${iso().starts} 回退：${iso().fallbacks} 重开：${iso().restores}`}</Text>
        <Text>{`待确认任务 ${iso().pending_task}：${iso().pending_label} · 任务票据：${iso().lease_token_label} · 重派检查：${iso().lease_resubmit_label}`}</Text>
        <Text>{`服务票据：${iso().service_ticket_label} · 旧回调：${iso().old_callback_label}（执行 ${iso().callback_count} 次）`}</Text>
        <Text>{`无关任务 ${iso().peer_label} · 个人数据：${iso().personal_label}`}</Text>
        <Button accessibilityLabel="故障操作 确认旧进程已停止" onPress={() => control("fault-ack", value().generation)}>
          <Text>确认旧进程已停止</Text>
        </Button>
        <Button accessibilityLabel="故障操作 关闭故障项 画册" onPress={() => control("fault-enable:画册", value().generation)}>
          <Text>关闭故障项 画册</Text>
        </Button>
        <Button accessibilityLabel="故障操作 启动 画册" onPress={() => control("fault-start", value().generation)}>
          <Text>启动 画册</Text>
        </Button>
      </View>}</If>
    </View>}</If>
  </View>;
}
mount(Services);
