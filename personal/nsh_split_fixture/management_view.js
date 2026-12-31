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
    const confirming = signal(false);
    const affected = signal(0);
    const text = element("text");
    insert(text, status);
    append(panel, text);
    let busy = false;
    async function request(action) {
        if (busy) return;
        busy = true;
        try {
            const receipt = await host.call(action, null);
            if (action === "pawko.app.uninstall.preview") affected.set(receipt.in_flight);
            confirming.set(action === "pawko.app.uninstall.preview");
            const parts = [
                action === "pawko.app.uninstall.cancel" ? "已取消卸载" :
                    action === "pawko.app.reinstall" ? "已重新安装，打开须重新授权" :
                    !receipt.installed ? "应用已卸载" : receipt.disabled ? "应用已停用" :
                        receipt.startup_failed ? "应用启动失败" : "打开应用须按现有规则授权",
                receipt.installed ? `保留已安装版本 ${receipt.build}` :
                    `已移除当前安装 · 卸载回执 ${receipt.uninstall_receipt}`,
                receipt.draft_retained ? "草稿和本地标题已保留" : "本机无已保存草稿",
            ];
            if (receipt.in_flight || receipt.startup_unconfirmed) parts.push("在途结果待核对");
            status.set(parts.join(" · "));
        } catch {
            confirming.set(false);
            status.set("操作结果未确认，请核对应用状态");
        } finally {
            busy = false;
        }
    }

    function control(label, action) {
        const button = element("view");
        prop(button, "role", "button");
        prop(button, "accessibilityLabel", label);
        prop(button, "onPress", () => request(action));
        const caption = element("text");
        insert(caption, label);
        append(button, caption);
        return button;
    }
    for (const [label, action] of [
        ["停用分账应用", "pawko.app.disable"],
        ["重新启用分账应用", "pawko.app.reenable"],
        ["查看分账应用卸载影响", "pawko.app.uninstall.preview"],
        ["重装分账应用", "pawko.app.reinstall"],
    ]) {
        append(panel, control(label, action));
    }
    insert(panel, () => {
        if (!confirming()) return null;
        const confirmation = element("view");
        const detail = element("text");
        insert(detail, "卸载会移除分账应用的当前安装和运行权限，停止新调用。保留本机草稿、标题、信任下限和回执。重装须另行批准和授权。");
        append(confirmation, detail);
        const impact = element("text");
        insert(impact, () => affected()
            ? `受影响的在途分账操作 ${affected()} 项，结果待核对`
            : "当前没有待核对的在途分账操作");
        append(confirmation, impact);
        append(confirmation, control("保留本机数据并卸载", "pawko.app.uninstall"));
        append(confirmation, control("取消卸载", "pawko.app.uninstall.cancel"));
        return confirmation;
    });
    void request("pawko.app.status");
    return panel;
});
