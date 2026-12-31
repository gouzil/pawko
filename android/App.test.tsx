import { expect, open, test } from "nsh/test";

const phone = { width: 390, height: 844, platform: "android", colorScheme: "light" } as const;

test("home uses the shared shell tokens and omits prototype controls", async () => {
  const app = await open("./App.tsx", phone);
  await app.waitFor("text:Pawko");

  expect(app.shows("text:等你确认")).toBe(true);
  expect(app.shows("text:正在做")).toBe(true);
  expect(app.shows("text:设备")).toBe(true);
  expect(app.shows("text:自动化")).toBe(true);
  expect(app.shows("text:周五日程冲突")).toBe(true);
  expect(app.shows("text:访谈录音转写")).toBe(true);
  expect(app.shows("text:MacBook Pro")).toBe(true);
  expect(app.shows("text:首页")).toBe(true);
  expect(app.shows("text:任务")).toBe(true);
  expect(app.shows("text:对话")).toBe(true);
  expect(app.shows("text:我的")).toBe(true);

  for (const forbidden of [
    "模拟开口",
    "模拟断网",
    "模拟插话",
    "重置",
    "切到地图",
    "通知栏",
    "锁屏",
    "开始模拟导航",
  ]) {
    expect(app.shows(`text:${forbidden}`)).toBe(false);
  }

  expect(app.layout("id:voice-bar")!.height).toBe(46);
  expect(app.viewStyle("id:voice-bar")!.cornerRadii).toEqual([16, 16, 16, 16]);
  expect(app.layout("id:bottom-nav")!.height).toBe(79);
  expect(app.spanStyle("text:Pawko").fontSize).toBe(23);
  expect(app.viewStyle("id:pending-card")!.cornerRadii).toEqual([17, 17, 17, 17]);
  expect(app.viewStyle("id:app-shell")!.backgroundColor).toBe("#f9f5efff");
  expect(app.viewStyle("id:voice-bar")!.backgroundColor).toBe("#fffefaff");
});

test("voice, map and floating paw share one Rust state", async () => {
  const app = await open("./App.tsx", phone);
  await app.waitFor("text:Pawko");
  await app.press("id:voice-fold");
  await app.waitFor("id:voice-pill");
  expect(app.shows("id:voice-bar")).toBe(false);

  await app.press("id:task-offline-map");
  await app.waitFor("text:沙坡尾");
  expect(app.shows("text:我的位置 → 沙坡尾")).toBe(true);
  expect(app.shows("text:14 分钟")).toBe(true);
  expect(app.shows("text:步行 · 960 米 · 沿大学路")).toBe(true);
  expect(app.shows("text:开始导航")).toBe(true);
  expect(app.shows("id:floating-paw")).toBe(true);
  expect(app.shows("text:正在听")).toBe(true);
  expect(app.shows("text:打断")).toBe(false);

  await app.press("id:route-start");
  await app.waitFor("id:voice-answer");
  expect(app.shows("text:正在回答")).toBe(true);
  expect(app.shows("text:打断")).toBe(true);
  expect(app.shows("text:静音")).toBe(true);
  expect(app.shows("text:结束")).toBe(true);
  expect(app.shows("text:隐藏")).toBe(true);
  expect(app.shows("text:结束导航")).toBe(true);

  await app.press("id:paw-interrupt");
  await app.waitUntil(() => app.shows("text:正在听") && !app.shows("text:打断"));
  expect(app.shows("text:静音")).toBe(true);

  await app.press("id:paw-mute");
  await app.waitFor("text:已静音");
  expect(app.shows("text:继续")).toBe(true);

  await app.press("id:paw-mute");
  await app.waitFor("text:正在听");

  await app.press("id:paw-hide");
  await app.waitUntil(() => !app.shows("id:floating-paw"));
  expect(app.shows("text:沙坡尾")).toBe(true);
});

test("map listening hides the paw until navigation answers", async () => {
  const app = await open("./App.tsx", phone);
  await app.waitFor("text:Pawko");
  await app.press("id:task-offline-map");
  await app.waitFor("text:沙坡尾");

  expect(app.shows("id:floating-paw")).toBe(false);
  expect(app.shows("text:打断")).toBe(false);

  await app.press("id:route-start");
  await app.waitFor("id:floating-paw");
  expect(app.shows("text:正在回答")).toBe(true);
  expect(app.shows("text:打断")).toBe(true);
});

test("task pause and appearance are Rust-driven", async () => {
  const app = await open("./App.tsx", phone);
  await app.waitFor("text:Pawko");
  await app.press("id:pause-download-classify");
  await app.waitFor("text:已暂停 · Mac · 已分类 36 / 52 个");
  expect(app.shows("text:2")).toBe(true);

  await app.press("id:appearance-button");
  await app.waitUntil(
    () => app.viewStyle("id:app-shell")!.backgroundColor === "#111211ff",
  );
  expect(app.viewStyle("id:voice-bar")!.backgroundColor).toBe("#1d1e1dff");

  await app.press("id:appearance-button");
  await app.waitUntil(
    () => app.viewStyle("id:app-shell")!.backgroundColor === "#f9f5efff",
  );
});
