import { append, element, insert, prop, setup } from "nsh:rt";
import { host, mount, signal } from "nsh";

setup(null, null, null, null, '{"id":"com.example.local-status","name":"Local status","version":"1","build":1,"development":true}');
const labels = __PAWKO_STATUS_LABELS__;
const controls = __PAWKO_MANAGEMENT_CONTROLS__;

mount(() => {
    const panel = element("view");
    for (const label of labels) {
        const row = element("text");
        insert(row, label);
        append(panel, row);
    }
    if (!controls) return panel;

    const status = signal("正在核对应用状态");
    const text = element("text");
    insert(text, status);
    append(panel, text);
    let busy = false;
    async function request(action) {
        if (busy) return;
        busy = true;
        try {
            const receipt = await host.call(action, null);
            const parts = [
                receipt.disabled ? "应用已停用" :
                    receipt.startup_failed ? "应用启动失败" : "打开应用须按现有规则授权",
                `保留已安装版本 ${receipt.build}`,
                receipt.draft_retained ? "草稿和本地标题已保留" : "本机无已保存草稿",
            ];
            if (receipt.in_flight || receipt.startup_unconfirmed) parts.push("在途结果待核对");
            status.set(parts.join(" · "));
        } catch {
            status.set("操作结果未确认，请核对应用状态");
        } finally {
            busy = false;
        }
    }

    for (const [label, action] of [
        ["停用分账应用", "pawko.app.disable"],
        ["重新启用分账应用", "pawko.app.reenable"],
    ]) {
        const button = element("view");
        prop(button, "role", "button");
        prop(button, "accessibilityLabel", label);
        prop(button, "onPress", () => request(action));
        const caption = element("text");
        insert(caption, label);
        append(button, caption);
        append(panel, button);
    }
    void request("pawko.app.status");
    return panel;
});
