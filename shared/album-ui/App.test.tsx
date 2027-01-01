import { expect, open, test } from "nsh/test";

test("uses authoritative snapshots and sends versioned intents", async () => {
  let snapshot = { task_id: "fixture-task", owner_id: "fixture-user", executing_device: "fixture-device", term: 1, revision: 1, view_id: "fixture-view",
    status: "review", cover: 1, count: 2, confirmed: false, receipt: null };
  const app = await open("./App.tsx", { platform: "macos", host: { handlers: {
    "album.snapshot": () => ({ snapshot }),
    "album.intent": (intent: any) => {
      if (intent.type === "select_cover") snapshot = { ...snapshot, cover: intent.cover, revision: 2 };
      else snapshot = { ...snapshot, confirmed: true, status: "running", revision: 3 };
      return null;
    },
  } } });
  await app.waitFor("text:当前封面：第 1 张");
  await app.press("选择第 2 张封面");
  await app.waitFor("text:当前封面：第 2 张");
  await app.press("确认导出");
  expect(app.host.calls().filter((c: any) => c.name === "album.intent")).toEqual([
    { name: "album.intent", data: { type: "select_cover", task_id: "fixture-task", expected_term: 1, expected_revision: 1, view_id: "fixture-view", cover: 2 } },
    { name: "album.intent", data: { type: "confirm_export", task_id: "fixture-task", expected_term: 1, expected_revision: 2, view_id: "fixture-view" } },
  ]);
});

test("rejects malformed host snapshots", async () => {
  const app = await open("./App.tsx", { platform: "macos", host: { handlers: {
    "album.snapshot": { snapshot: { task_id: "fixture", owner_id: "fixture", executing_device: "fixture", term: 1, revision: 1, view_id: "fixture-view",
      status: "review", cover: 1, count: 999999, confirmed: false, receipt: null } },
    "album.intent": null,
  } } });
  await app.waitFor("text:相册暂不可用，请返回可信界面");
  expect(app.shows("确认导出")).toBe(false);
});

test("suppresses the page confirmation when the shell owns export", async () => {
  const snapshot = { task_id: "fixture-task", owner_id: "fixture-user", executing_device: "fixture-device", term: 1, revision: 1,
    view_id: "fixture-view", status: "review", cover: 1, count: 2, confirmed: false, receipt: null };
  const app = await open("./App.tsx", { host: { handlers: {
    "album.snapshot": () => ({ snapshot, shell_confirm: true }),
    "album.intent": null,
  } } });
  await app.waitFor("text:当前封面：第 1 张");
  expect(app.shows("确认导出")).toBe(false);
});

test("cover buttons expose selected and hover styles and press intent", async () => {
  let snapshot = { task_id: "fixture-task", owner_id: "fixture-user", executing_device: "fixture-device", term: 1, revision: 1,
    view_id: "fixture-view", status: "review", cover: 1, count: 2, confirmed: false, receipt: null };
  const app = await open("./App.tsx", { platform: "macos", host: { handlers: {
    "album.snapshot": () => ({ snapshot, shell_confirm: true }),
    "album.intent": (intent: any) => {
      if (intent.type === "select_cover") snapshot = { ...snapshot, cover: intent.cover, revision: snapshot.revision + 1 };
      return null;
    },
  } } });
  await app.waitFor("text:当前封面：第 1 张");

  const selected = app.viewStyle("label:选择第 1 张封面")!;
  expect(selected.backgroundColor).toBe("#ff99491f");
  expect(selected.borderColors?.[0]).toBe("#ffae72ff");
  expect(selected.cornerRadii?.[0]).toBe(11);

  await app.hover("label:选择第 2 张封面");
  expect(app.viewStyle("label:选择第 2 张封面")!.backgroundColor).toBe("#ffffff12");

  await app.press("label:选择第 2 张封面");
  await app.waitFor("text:当前封面：第 2 张");
  expect(app.host.calls().filter((c: any) => c.name === "album.intent").length).toBe(1);
});

test("disabled cover and export buttons dim and stop input", async () => {
  const snapshot = { task_id: "fixture-task", owner_id: "fixture-user", executing_device: "fixture-device", term: 1, revision: 1,
    view_id: "fixture-view", status: "running", cover: 1, count: 2, confirmed: false, receipt: null };
  const app = await open("./App.tsx", { platform: "macos", host: { handlers: {
    "album.snapshot": () => ({ snapshot, shell_confirm: false }),
    "album.intent": null,
  } } });
  await app.waitFor("text:当前封面：第 1 张");

  expect(app.enabled("label:选择第 1 张封面")).toBe(false);
  expect(app.enabled("label:确认导出")).toBe(false);
  expect(app.viewStyle("label:选择第 1 张封面")!.effectiveOpacity).toBe(0.5);
});

test("confirm export button uses the primary hover token", async () => {
  const snapshot = { task_id: "fixture-task", owner_id: "fixture-user", executing_device: "fixture-device", term: 1, revision: 1,
    view_id: "fixture-view", status: "review", cover: 1, count: 2, confirmed: false, receipt: null };
  const app = await open("./App.tsx", { platform: "macos", host: { handlers: {
    "album.snapshot": () => ({ snapshot, shell_confirm: false }),
    "album.intent": null,
  } } });
  await app.waitFor("label:确认导出");

  await app.hover("label:确认导出");
  expect(app.viewStyle("label:确认导出")!.backgroundColor).toBe("#ffa45aff");
});
