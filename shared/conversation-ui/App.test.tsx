import { expect, open, test } from "nsh/test";

test("session buttons expose selected and hover styles and press intent", async () => {
  let state = {
    generation: "1",
    current: "",
    title: "主对话",
    history: "合成历史",
    sessions: [{ id: "", title: "主对话" }, { id: "album-1", title: "旅行相册" }],
  };
  const app = await open("./App.tsx", { platform: "macos", host: { handlers: {
    "conversation.snapshot": () => state,
    "conversation.select": (data: any) => { state = { ...state, current: data.id }; return null; },
  } } });
  await app.waitFor("label:会话 主对话");

  const selected = app.viewStyle("label:会话 主对话")!;
  expect(selected.backgroundColor).toBe("#ff99491f");
  expect(selected.borderColors?.[0]).toBe("#ffae72ff");
  expect(selected.cornerRadii?.[0]).toBeGreaterThan(0);

  await app.hover("label:会话 旅行相册");
  expect(app.viewStyle("label:会话 旅行相册")!.backgroundColor).toBe("#ffffff12");

  await app.press("label:会话 旅行相册");
  expect(app.host.calls().filter((c: any) => c.name === "conversation.select").length).toBe(1);
});
