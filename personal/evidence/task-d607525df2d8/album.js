import { append, bindProp, element, insert, prop, setup } from "nsh:rt";
import { host, mount, signal } from "nsh";

setup(null, null, null, null, '{"id":"com.example.n05-album","name":"Synthetic N05","version":"1","build":1,"development":true}');
const state = signal("载入中");
const photos = signal([]);

async function act(action) {
    const result = await host.call("pawko.test.album", {action});
    if (result.photos) photos.set(result.photos);
    state.set(result.notice);
}

mount(() => {
    const view = element("view");
    prop(view, "style", {width: 360, padding: 12, gap: 8});
    const status = element("text");
    insert(status, state);
    append(view, status);
    for (const index of [0, 1]) {
        const image = element("image");
        prop(image, "style", {width: 30, height: 30});
        bindProp(image, "src", () => photos()[index] || "");
        append(view, image);
    }
    for (const [label, action] of [
        ["预览相册", "preview"],
        ["生成本机相册", "archive"],
        ["预览目标目录", "destination"],
        ["提交到目录", "copy"],
        ["核对原产物", "reconcile"],
    ]) {
        const button = element("view");
        prop(button, "accessibilityLabel", label);
        prop(button, "onPress", () => act(action));
        const text = element("text");
        insert(text, label);
        append(button, text);
        append(view, button);
    }
    void act("status");
    return view;
});
