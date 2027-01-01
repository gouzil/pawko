import { expect, open, test } from "nsh/test";

const cards = [
  { id: "album-1", title: "旅行相册", group: "等你确认", body: "选择封面 · 12 张照片", actions: ["确认导出"] },
  { id: "receipt-1", title: "12 月报销单", group: "", body: "选择保存位置 · 6 张票据", actions: ["确认保存"] },
  { id: "voice-1", title: "访谈录音转写", group: "正在做", body: "Mac · 18 / 32 分钟", actions: ["暂停任务"] },
];

test("task list buttons expose selected and hover styles and press intent", async () => {
  let state = { generation: "1", mode: "list", selected: 0, cards };
  const app = await open("./App.tsx", { platform: "macos", host: { handlers: {
    "tasks.snapshot": () => state,
    "tasks.select": (data: any) => { state = { ...state, selected: data.index }; return null; },
    "tasks.action": null,
  } } });
  await app.waitFor("text:旅行相册");

  const selected = app.viewStyle("label:任务 旅行相册")!;
  expect(selected.backgroundColor).toBe("#ff99491f");
  expect(selected.borderColors?.[0]).toBe("#ffae72ff");
  expect(selected.cornerRadii).toEqual([8, 8, 8, 8]);

  await app.hover("label:任务 12 月报销单");
  expect(app.viewStyle("label:任务 12 月报销单")!.backgroundColor).toBe("#ffffff12");

  await app.press("label:任务 12 月报销单");
  expect(app.host.calls().filter((c: any) => c.name === "tasks.select").length).toBe(1);
});

test("task detail action buttons expose hover style and press intent", async () => {
  const state = { generation: "1", mode: "detail", selected: 2, cards };
  const app = await open("./App.tsx", { platform: "macos", host: { handlers: {
    "tasks.snapshot": () => state,
    "tasks.select": null,
    "tasks.action": () => null,
  } } });
  await app.waitFor("label:操作 暂停任务");

  await app.hover("label:操作 暂停任务");
  expect(app.viewStyle("label:操作 暂停任务")!.backgroundColor).toBe("#ffffff12");

  await app.press("label:操作 暂停任务");
  expect(app.host.calls().filter((c: any) => c.name === "tasks.action").length).toBe(1);
});
