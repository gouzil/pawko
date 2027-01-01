import { host, Image, mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";

type Snapshot = {
  task_id: string; owner_id: string; executing_device: string; term: number; revision: number; view_id: string;
  status: "review" | "running" | "paused" | "pause_pending" | "stop_unconfirmed" | "waiting_transfer" | "authorization_required" | "verifying" | "done" | "cancelled" | "failed";
  cover: number; count: number; confirmed: boolean; receipt: { digest: string } | null;
};
type AlbumView = { snapshot: Snapshot; preview_data_uri?: string; result_label?: string; shell_confirm?: boolean; supports_photo_picker?: boolean };
type Intent =
  | { type: "select_cover"; task_id: string; expected_term: number; expected_revision: number; view_id: string; cover: number }
  | { type: "confirm_export"; task_id: string; expected_term: number; expected_revision: number; view_id: string };

const labels: Record<Snapshot["status"], string> = {
  review: "待确认", running: "执行中", paused: "已暂停", pause_pending: "暂停中",
  stop_unconfirmed: "尚未确认停止", waiting_transfer: "等待接手", authorization_required: "待授权",
  verifying: "结果待核实", done: "已完成", cancelled: "已取消", failed: "失败",
};
function valid(value: any): value is AlbumView {
  const s = value?.snapshot;
  return !!s && (value.preview_data_uri == null || typeof value.preview_data_uri === "string") &&
    (value.result_label == null || typeof value.result_label === "string") &&
    (value.shell_confirm == null || typeof value.shell_confirm === "boolean") &&
    (value.supports_photo_picker == null || typeof value.supports_photo_picker === "boolean") && typeof s.task_id === "string" && s.task_id.length > 0 &&
    typeof s.owner_id === "string" && s.owner_id.length > 0 &&
    typeof s.executing_device === "string" && s.executing_device.length > 0 &&
    Number.isSafeInteger(s.term) && s.term >= 1 && typeof s.view_id === "string" && s.view_id.length > 0 &&
    Number.isSafeInteger(s.revision) && s.revision >= 0 &&
    Number.isInteger(s.count) && s.count >= 1 && s.count <= 60 &&
    Number.isInteger(s.cover) && s.cover >= 1 && s.cover <= s.count &&
    Object.prototype.hasOwnProperty.call(labels, s.status) && typeof s.confirmed === "boolean" &&
    (s.status !== "done" || (typeof s.receipt?.digest === "string" && s.receipt.digest.length > 0));
}

function Album() {
  const current = signal<AlbumView | null>(null);
  const busy = signal(false);
  const notice = signal("正在读取相册");
  let load = 0;

  async function refresh() {
    const turn = ++load;
    try {
      const result = await host.call("album.snapshot");
      if (turn !== load) return;
      if (result !== null && !valid(result)) throw new Error("invalid snapshot");
      current.set(result as AlbumView | null);
      notice.set(result ? "" : "暂无可显示的相册");
    } catch (_) {
      if (turn !== load) return;
      current.set(null); notice.set("相册暂不可用，请返回可信界面");
    }
  }
  async function submit(intent: Intent) {
    if (busy()) return;
    busy.set(true);
    try { await host.call("album.intent", intent); await refresh(); }
    catch (_) { notice.set("操作未完成，请刷新后重试"); }
    finally { busy.set(false); }
  }
  async function choosePhotos() {
    if (busy()) return;
    busy.set(true);
    try { await host.call("album.choose_photos"); notice.set("已取消选择"); }
    catch (_) { notice.set("未导入：素材授权暂不可用"); }
    finally { busy.set(false); }
  }
  function preview(uri?: string) {
    return uri && uri.length <= 3_000_000 && /^data:image\/(png|jpeg);base64,[A-Za-z0-9+/=]+$/.test(uri) ? uri : "";
  }
  host.on("album.changed", () => { void refresh(); });
  host.on("identity.changed", () => { current.set(null); notice.set("正在切换身份"); void refresh(); });
  void refresh();

  return (
    <View class="flex-1 gap-4 p-5 bg-background">
      <Text class="text-2xl font-semibold text-foreground">旅行相册</Text>
      <Text>{notice()}</Text>
      <If when={current()}>{(value) => (
        <View class="flex-1 gap-3">
          <Text>{`执行设备：${value().snapshot.executing_device} · 状态：${labels[value().snapshot.status]}`}</Text>
          <Text>{`当前封面：第 ${value().snapshot.cover} 张`}</Text>
          <If when={value().supports_photo_picker === true}>
            <Button accessibilityLabel="选择相册图片" disabled={busy() || value().snapshot.status !== "review" || value().snapshot.confirmed}
              onPress={() => { void choosePhotos(); }}
              class="rounded-lg border border-border bg-secondary px-3 py-2 hover:bg-hover active:bg-sel disabled:opacity-50">
              <Text class="text-foreground">选择图片</Text>
            </Button>
          </If>
          <If when={preview(value().preview_data_uri)}>{(src) => (
            <View class="w-full rounded-[11px] overflow-hidden">
              <Image src={src()} accessibilityLabel="当前封面预览" style={{ width: "100%", height: 200 }} />
            </View>
          )}</If>
          <View class="flex-row flex-wrap gap-2">
            <Each of={Array.from({ length: value().snapshot.count }, (_, i) => i + 1)}>{(index) => (
              <Button accessibilityLabel={`选择第 ${index()} 张封面`} selected={value().snapshot.cover === index()}
                disabled={busy() || value().snapshot.status !== "review" || value().snapshot.confirmed}
                onPress={() => submit({ type: "select_cover", task_id: value().snapshot.task_id, expected_term: value().snapshot.term, expected_revision: value().snapshot.revision, view_id: value().snapshot.view_id, cover: index() })}
                class="w-14 h-10 rounded-[11px] border border-border bg-secondary p-0 hover:bg-hover active:bg-sel selected:border-hot selected:bg-sel disabled:opacity-50">
                <View class="w-full h-full items-center justify-center rounded-[11px]">
                  <If when={value().snapshot.cover === index()}>
                    <Text class="text-[13px] font-semibold text-hot">✓</Text>
                  </If>
                  <If when={value().snapshot.cover !== index()}>
                    <Text class="text-[11px] font-semibold text-foreground">{`${index()}`}</Text>
                  </If>
                </View>
              </Button>
            )}</Each>
          </View>
          <Text>{value().result_label || "结果保存在执行设备的私有存档"}</Text>
          <If when={!value().shell_confirm}>
            <Button accessibilityLabel="确认导出" disabled={busy() || value().snapshot.status !== "review" || value().snapshot.confirmed}
              onPress={() => submit({ type: "confirm_export", task_id: value().snapshot.task_id, expected_term: value().snapshot.term, expected_revision: value().snapshot.revision, view_id: value().snapshot.view_id })}
              class="rounded-lg bg-primary px-4 py-3 hover:bg-primary-hover active:bg-primary-pressed disabled:opacity-50">
              <Text class="text-primary-foreground">确认导出</Text>
            </Button>
          </If>
        </View>
      )}</If>
    </View>
  );
}
mount(Album);
