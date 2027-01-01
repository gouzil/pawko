import { expect, open, test } from "nsh/test";
import {
  FACE_PATHS,
  ICON_PATHS,
  PAW_PAD,
  drawBrandFace,
  drawPaw,
} from "./shell-art";

const phone = { width: 390, height: 844, platform: "android", colorScheme: "light" } as const;

function recordingCanvas() {
  const calls: { op: string; color?: string; width?: number; d?: string; args?: number[] }[] = [];
  const cx: any = {
    fillStyle: "",
    strokeStyle: "",
    lineWidth: 0,
    lineCap: "",
    lineJoin: "",
    save() {},
    restore() {},
    translate() {},
    scale() {},
    rotate() {},
    beginPath() {},
    roundRect() {},
    moveTo() {},
    lineTo() {},
    ellipse(...args: number[]) {
      calls.push({ op: "ellipse", args });
    },
    arc(...args: number[]) {
      calls.push({ op: "arc", args });
    },
    fill(path?: any) {
      calls.push({ op: "fill", color: this.fillStyle, d: path?.d });
    },
    stroke(path?: any) {
      calls.push({ op: "stroke", color: this.strokeStyle, width: this.lineWidth, d: path?.d });
    },
  };
  return { cx, calls };
}

class TestPath {
  d: string;
  constructor(d: string) {
    this.d = d;
  }
}

function findLayoutNode(app: any, testID: string): any {
  const walk = (nodes: any[]): any => {
    for (const node of nodes) {
      if (node.testID === testID) return node;
      const found = walk(node.children);
      if (found) return found;
    }
    return null;
  };
  return walk(app.layoutTree());
}

function waveBars(app: any, testID: string): any[] {
  return findLayoutNode(app, testID)?.children ?? [];
}

const forbiddenPrototypeControls = [
  "模拟开口",
  "模拟断网",
  "模拟插话",
  "重置",
  "切到地图",
  "通知栏",
  "锁屏",
  "开始模拟导航",
];

const forbiddenDemoData = [
  "周五日程冲突",
  "报销单导出",
  "访谈录音转写",
  "下载文件分类",
  "离线地图下载",
  "MacBook Pro",
  "Redmi K30",
  "Mac mini",
  "2 / 3 在线",
  "2 条启用",
  "21:00 整理桌面",
  "01:23",
  "沙坡尾",
  "厦门大学",
  "厦门湾",
  "14 分钟",
  "960 米",
  "沿大学路",
];

const forbiddenTestEntry = [
  "测试入口",
  "测试：回到空闲",
  "测试：进入监听",
  "测试：进入回答",
  "关闭测试入口",
];

test("product entry starts idle, uses shared tokens, and omits demo data", async () => {
  const app = await open("./App.tsx", phone);
  await app.waitFor("text:Pawko");

  for (const heading of ["等你确认", "正在做", "设备", "自动化"]) {
    expect(app.shows(`text:${heading}`)).toBe(true);
  }
  for (const empty of [
    "尚未同步待确认事项",
    "尚未同步进行中的任务",
    "尚未同步设备状态",
    "尚未同步自动化状态",
  ]) {
    expect(app.shows(`text:${empty}`)).toBe(true);
  }
  for (const label of ["首页", "任务", "对话", "设备", "我的"]) {
    expect(app.shows(`text:${label}`)).toBe(true);
  }
  for (const forbidden of [
    ...forbiddenPrototypeControls,
    ...forbiddenDemoData,
    ...forbiddenTestEntry,
  ]) {
    expect(app.shows(`text:${forbidden}`)).toBe(false);
  }
  expect(app.shows("text:语音未连接")).toBe(true);
  expect(app.shows("text:正在听")).toBe(false);
  expect(app.shows("text:正在回答")).toBe(false);
  expect(app.shows("text:静音")).toBe(false);
  expect(app.shows("text:结束")).toBe(false);
  expect(app.shows("text:收起")).toBe(false);
  expect(app.shows("text:语音已结束")).toBe(false);
  for (const hidden of [
    "id:voice-fold",
    "id:voice-mute",
    "id:voice-end",
    "id:voice-pill",
    "id:voice-ended-bar",
    "id:floating-paw",
    "id:test-controls",
    "id:test-listen",
    "id:test-answer",
  ]) {
    expect(app.shows(hidden)).toBe(false);
  }

  expect(app.layout("id:voice-bar")!.height).toBe(46);
  expect(app.viewStyle("id:voice-bar")!.cornerRadii).toEqual([16, 16, 16, 16]);
  expect(app.viewStyle("id:voice-bar")!.borderWidths).toEqual([1, 1, 1, 1]);
  expect(app.viewStyle("id:voice-bar")!.borderColors?.[0]).toBe("#ede6ddff");
  expect(app.layout("id:bottom-nav")!.height).toBe(79);
  expect(app.viewStyle("id:bottom-nav")!.borderWidths).toEqual([1, 0, 0, 0]);
  expect(app.viewStyle("id:bottom-nav")!.borderColors?.[0]).toBe("#ede6ddff");
  expect(app.spanStyle("text:Pawko").fontSize).toBe(23);
  expect(app.viewStyle("id:pending-card")!.cornerRadii).toEqual([17, 17, 17, 17]);
  expect(app.viewStyle("id:app-shell")!.backgroundColor).toBe("#f9f5efff");
  expect(app.viewStyle("id:voice-bar")!.backgroundColor).toBe("#fffefaff");
  expect(app.viewStyle("id:pending-card")!.backgroundColor).toBe("#fffefaff");
  expect(app.spanStyle("text:Pawko").color).toBe("#302922ff");
  expect(app.spanStyle("text:语音未连接").color).toBe("#796e64ff");
  expect(app.layout("id:voice-idle-icon")!.width).toBe(17);

  expect(app.layout("id:brand-face")!.width).toBe(35);
  expect(app.layout("id:brand-face")!.height).toBe(35);
  expect(app.viewStyle("id:brand-face")!.cornerRadii).toEqual([13, 13, 13, 13]);
  expect(app.viewStyle("id:brand-face")!.backgroundColor).toBe("#ffdda5ff");
  expect(app.layout("id:automation-icon")!.width).toBe(21);
  expect(app.shows("id:automation-icon")).toBe(true);
  expect(app.layout("id:automation-icon-box")!.width).toBe(37);
  expect(app.layout("id:automation-icon-box")!.height).toBe(39);
  expect(app.viewStyle("id:automation-icon-box")!.cornerRadii).toEqual([11, 11, 11, 11]);
  expect(app.viewStyle("id:automation-icon-box")!.backgroundColor).toBe("#ffe9d6ff");
  for (const button of ["id:search-button", "id:appearance-button"]) {
    expect(app.layout(button)!.width).toBe(37);
    expect(app.layout(button)!.height).toBe(37);
    expect(app.viewStyle(button)!.cornerRadii).toEqual([19, 19, 19, 19]);
  }
  expect(app.layout("id:nav-home")!.width).toBe(60);
  expect(app.layout("id:nav-home")!.height).toBeGreaterThanOrEqual(51);
  expect(app.viewStyle("id:nav-home")!.cornerRadii).toEqual([15, 15, 15, 15]);
  expect(app.layout("id:nav-home-icon")!.width).toBe(21);
  expect(app.spanStyle("text:首页").fontSize).toBe(11);
  expect(app.spanStyle("text:首页").color).toBe("#c9521bff");
  expect(app.spanStyle("text:对话").color).toBe("#796e64ff");
});

test("idle map has no floating paw or voice controls", async () => {
  const app = await open("./App.tsx", phone);
  await app.waitFor("text:Pawko");
  await app.press("id:nav-tasks");
  await app.waitFor("text:任务状态尚未同步。");
  expect(app.shows("text:打开地图")).toBe(true);

  await app.press("id:open-map");
  await app.waitFor("text:尚未选择目的地");
  expect(app.shows("text:路线信息尚未同步")).toBe(true);
  expect(app.shows("text:搜索目的地")).toBe(true);
  expect(app.shows("text:开始导航")).toBe(true);
  expect(app.shows("text:语音未连接")).toBe(false);
  expect(app.shows("text:正在听")).toBe(false);
  expect(app.shows("text:静音")).toBe(false);
  expect(app.shows("id:floating-paw")).toBe(false);
  expect(app.shows("id:paw-toggle")).toBe(false);
  expect(app.shows("id:paw-mute")).toBe(false);
  expect(app.shows("id:paw-end")).toBe(false);
  expect(app.shows("id:paw-hide")).toBe(false);
  for (const forbidden of ["沙坡尾", "厦门大学", "厦门湾", "14 分钟", "960 米", "沿大学路"]) {
    expect(app.shows(`text:${forbidden}`)).toBe(false);
  }
  expect(app.layout("id:map-search")!.y).toBe(17);
  expect(app.layout("id:map-search")!.height).toBe(52);
  expect(app.viewStyle("id:map-search")!.cornerRadii).toEqual([26, 26, 26, 26]);
  expect(app.viewStyle("id:map-search")!.boxShadow).toEqual([
    { x: 0, y: 3, blur: 11, spread: 0, color: "#14312217", inset: false },
  ]);
  expect(app.layout("id:route-disabled")!.height).toBe(46);
  expect(app.viewStyle("id:route-disabled")!.cornerRadii).toEqual([22, 22, 22, 22]);
  expect(app.viewStyle("id:route-disabled")!.backgroundColor).toBe("#147a64ff");
  expect(app.viewStyle("id:route-disabled")!.opacity).toBeCloseTo(0.45, 5);
  expect(app.spanStyle("text:开始导航").fontSize).toBe(13.5);
  expect(app.spanStyle("text:开始导航").color).toBe("#ffffffff");
});

test("test-only entry drives listening, folded, and answering paw states", async () => {
  const app = await open("./AppTestEntry.tsx", phone);
  await app.waitFor("text:Pawko");
  expect(app.shows("id:test-controls")).toBe(true);
  expect(app.shows("text:语音未连接")).toBe(true);

  await app.press("id:test-listen");
  await app.waitFor("text:正在听");
  expect(app.shows("text:语音未连接")).toBe(false);
  expect(app.shows("id:voice-fold")).toBe(true);
  expect(app.shows("id:voice-mute")).toBe(true);
  expect(app.shows("id:voice-end")).toBe(true);
  expect(app.shows("id:floating-paw")).toBe(false);
  expect(waveBars(app, "voice-wave").length).toBe(7);
  expect(waveBars(app, "voice-wave").map((bar: any) => bar.frame.height)).toEqual([
    8, 15, 22, 12, 18, 10, 14,
  ]);

  expect(app.layout("id:voice-fold")!.width).toBe(38);
  expect(app.layout("id:voice-fold")!.height).toBe(39);
  expect(app.spanStyle("text:收起").fontSize).toBe(11);
  expect(app.spanStyle("text:收起").color).toBe("#796e64ff");
  expect(app.layout("id:voice-mute")!.width).toBeGreaterThanOrEqual(37);
  expect(app.layout("id:voice-mute")!.height).toBe(40);
  expect(app.viewStyle("id:voice-mute")!.cornerRadii).toEqual([14, 14, 14, 14]);
  expect(app.spanStyle("text:静音").fontSize).toBe(13);
  expect(app.spanStyle("text:静音").color).toBe("#302922ff");
  expect(app.shows("id:voice-mute-icon")).toBe(true);
  expect(app.layout("id:voice-end")!.width).toBeGreaterThanOrEqual(42);
  expect(app.layout("id:voice-end")!.height).toBe(34);
  expect(app.viewStyle("id:voice-end")!.cornerRadii).toEqual([12, 12, 12, 12]);
  expect(app.viewStyle("id:voice-end")!.backgroundColor).toBe("#fce6dfff");
  expect(app.spanStyle("text:结束").fontSize).toBe(13);
  expect(app.spanStyle("text:结束").color).toBe("#c14731ff");

  await app.press("id:voice-fold");
  await app.waitFor("id:voice-pill");
  expect(waveBars(app, "pill-wave").length).toBe(7);
  expect(waveBars(app, "pill-wave").map((bar: any) => bar.frame.height)).toEqual([
    8, 15, 22, 12, 18, 10, 14,
  ]);
  await app.press("id:nav-tasks");
  await app.waitFor("text:任务状态尚未同步。");
  await app.press("id:open-map");
  await app.waitFor("id:floating-paw");
  expect(app.shows("text:正在听")).toBe(true);
  expect(app.shows("text:打断")).toBe(false);
  const search = app.layout("id:map-search")!;
  const paw = app.layout("id:floating-paw")!;
  expect(search.y).toBe(17);
  expect(search.height).toBe(52);
  expect(paw.y).toBe(80);
  expect(paw.y - (search.y + search.height)).toBe(11);
  expect(paw.height).toBeGreaterThanOrEqual(42);
  expect(waveBars(app, "paw-wave").length).toBe(7);
  expect(waveBars(app, "paw-wave").map((bar: any) => bar.frame.height)).toEqual([
    8, 15, 22, 12, 18, 10, 14,
  ]);
  expect(app.layout("id:paw-icon")!.width).toBe(19);
  expect(app.viewStyle("id:floating-paw")!.cornerRadii).toEqual([24, 24, 24, 24]);
  expect(app.viewStyle("id:floating-paw")!.backgroundColor).toBe("#26252aff");
  expect(app.viewStyle("id:floating-paw")!.boxShadow).toEqual([
    { x: 0, y: 3, blur: 14, spread: 0, color: "#13181e33", inset: false },
  ]);

  await app.press("id:paw-toggle");
  await app.waitFor("text:静音");
  expect(app.shows("text:结束")).toBe(true);
  expect(app.shows("text:隐藏")).toBe(true);
  for (const side of ["id:paw-mute", "id:paw-end", "id:paw-hide"]) {
    expect(app.layout(side)!.height).toBe(42);
    expect(app.viewStyle(side)!.borderWidths).toEqual([0, 0, 0, 1]);
    expect(app.viewStyle(side)!.borderColors?.[3]).toBe("#ffffff36");
  }
  expect(app.spanStyle("text:静音").color).toBe("#ffffffff");
  expect(app.spanStyle("text:结束").color).toBe("#ffc3baff");
  expect(app.spanStyle("text:隐藏").color).toBe("#e4dfdcff");
  await app.press("id:paw-mute");
  await app.waitFor("text:已静音");
  expect(app.shows("text:继续")).toBe(true);
  await app.press("id:paw-mute");
  await app.waitFor("text:正在听");

  await app.press("id:test-answer");
  await app.waitFor("text:正在回答");
  expect(app.shows("id:paw-interrupt")).toBe(true);
  expect(app.layout("id:paw-interrupt")!.height).toBe(42);
  expect(app.viewStyle("id:paw-interrupt")!.borderWidths).toEqual([0, 0, 0, 1]);
  expect(app.viewStyle("id:paw-interrupt")!.borderColors?.[3]).toBe("#ffffff36");
  expect(app.spanStyle("text:打断").fontSize).toBe(13);
  expect(app.spanStyle("text:打断").color).toBe("#ffffffff");
  expect(waveBars(app, "paw-wave").length).toBe(7);
  expect(app.shows("text:打断")).toBe(true);
  await app.press("id:paw-interrupt");
  await app.waitFor("text:正在听");
  expect(app.shows("text:正在回答")).toBe(false);

  await app.press("id:test-idle");
  expect(app.shows("id:floating-paw")).toBe(false);
  expect(app.shows("id:voice-fold")).toBe(false);
  expect(app.shows("id:voice-mute")).toBe(false);
  expect(app.shows("id:voice-end")).toBe(false);
  await app.back();
  await app.back();
  await app.waitFor("text:语音未连接");
});

test("test-only answering state uses shared light and dark tokens", async () => {
  const app = await open("./AppTestEntry.tsx", phone);
  await app.waitFor("text:Pawko");
  await app.press("id:test-answer");
  await app.waitFor("text:正在回答");
  await app.press("id:test-hide");
  await app.waitFor("text:正在回答");
  expect(app.shows("id:test-controls")).toBe(false);
  expect(app.layout("id:voice-interrupt")!.height).toBe(34);
  expect(app.spanStyle("text:打断").fontSize).toBe(12.5);
  expect(app.spanStyle("text:打断").color).toBe("#c9521bff");
  expect(waveBars(app, "voice-wave").length).toBe(7);

  await app.press("id:appearance-button");
  await app.waitUntil(
    () => app.viewStyle("id:app-shell")!.backgroundColor === "#111211ff",
  );
  expect(app.viewStyle("id:voice-bar")!.backgroundColor).toBe("#1d1e1dff");
  expect(app.viewStyle("id:voice-end")!.backgroundColor).toBe("#422824ff");
  expect(app.spanStyle("text:结束").color).toBe("#ff8277ff");
  expect(app.spanStyle("text:静音").color).toBe("#f6f3eeff");
  expect(app.spanStyle("text:首页").color).toBe("#ff9b5fff");
  expect(app.spanStyle("text:正在回答").color).toBe("#79d6a8ff");
  expect(app.spanStyle("text:打断").color).toBe("#ff9b5fff");
  expect(app.viewStyle("id:brand-face")!.backgroundColor).toBe("#ffdda5ff");

  await app.press("id:appearance-button");
  await app.waitUntil(
    () => app.viewStyle("id:app-shell")!.backgroundColor === "#f9f5efff",
  );
  expect(app.viewStyle("id:voice-end")!.backgroundColor).toBe("#fce6dfff");
});

test("test-only folded answering pill uses prototype light and dark tones", async () => {
  const app = await open("./AppTestEntry.tsx", phone);
  await app.waitFor("text:Pawko");
  await app.press("id:test-answer");
  await app.waitFor("text:正在回答");
  await app.press("id:voice-fold");
  await app.waitFor("id:voice-pill");
  expect(app.shows("id:voice-bar")).toBe(false);
  expect(waveBars(app, "pill-wave").length).toBe(7);
  expect(app.layout("id:voice-pill")!.height).toBe(35);
  expect(app.viewStyle("id:voice-pill")!.cornerRadii).toEqual([25, 25, 25, 25]);
  expect(app.viewStyle("id:voice-pill")!.backgroundColor).toBe("#e8f4e9ff");
  expect(app.spanStyle("text:正在回答").fontSize).toBe(13);
  expect(app.spanStyle("text:正在回答").color).toBe("#207559ff");

  await app.press("id:appearance-button");
  await app.waitUntil(
    () => app.viewStyle("id:app-shell")!.backgroundColor === "#111211ff",
  );
  expect(app.viewStyle("id:voice-pill")!.backgroundColor).toBe("#213a30ff");
  expect(app.spanStyle("text:正在回答").color).toBe("#79d6a8ff");
});

test("test-only ended voice shows a static terminal bar without controls", async () => {
  const app = await open("./AppTestEntry.tsx", phone);
  await app.waitFor("text:Pawko");
  await app.press("id:test-listen");
  await app.waitFor("text:正在听");
  await app.press("id:voice-end");
  await app.waitFor("text:语音已结束");
  expect(app.shows("id:voice-ended-bar")).toBe(true);
  expect(app.shows("id:voice-bar")).toBe(false);
  expect(app.layout("id:voice-ended-bar")!.height).toBe(46);
  expect(app.viewStyle("id:voice-ended-bar")!.cornerRadii).toEqual([16, 16, 16, 16]);
  expect(app.viewStyle("id:voice-ended-bar")!.backgroundColor).toBe("#fffefaff");
  expect(app.spanStyle("text:语音已结束").fontSize).toBe(13);
  expect(app.spanStyle("text:语音已结束").color).toBe("#796e64ff");
  expect(app.layout("id:voice-ended-icon")!.width).toBe(17);
  for (const gone of [
    "id:voice-resume",
    "id:voice-end",
    "id:voice-fold",
    "id:voice-mute",
    "id:voice-pill",
  ]) {
    expect(app.shows(gone)).toBe(false);
  }
  for (const label of ["继续", "结束", "静音", "收起"]) {
    expect(app.shows(`text:${label}`)).toBe(false);
  }
  await app.press("id:test-idle");
  await app.waitFor("text:语音未连接");
  expect(app.shows("id:voice-ended-bar")).toBe(false);
});

test("brand avatar and paw draw the prototype geometry", () => {
  const avatar = recordingCanvas();
  drawBrandFace(avatar.cx, TestPath as any);
  const avatarFills = avatar.calls.filter((c) => c.op === "fill").map((c) => c.color);
  for (const color of ["#ffdda5", "#ff9a41", "#fff1cd", "#538ac0", "#3b291e", "#f0794b"]) {
    expect(avatarFills).toContain(color);
  }
  expect(avatarFills).not.toContain("#ef6e2d");
  const avatarStrokes = avatar.calls.filter((c) => c.op === "stroke").map((c) => c.color);
  for (const color of ["#452a1e", "#b85625", "#b34c23", "#f6e8c9"]) {
    expect(avatarStrokes).toContain(color);
  }
  expect(avatar.calls.some((c) => c.d === FACE_PATHS.head)).toBe(true);
  expect(avatar.calls.some((c) => c.d === FACE_PATHS.innerEars)).toBe(true);
  expect(avatar.calls.some((c) => c.d === FACE_PATHS.muzzle)).toBe(true);
  expect(avatar.calls.some((c) => c.d === FACE_PATHS.mouth)).toBe(true);
  expect(FACE_PATHS.head).toContain("M129 205");
  expect(FACE_PATHS.outerWhiskers).toContain("m135 228-22-6");

  expect(ICON_PATHS.home).toBe(
    "m3 10 9-7.4 9 7.4v9a2 2 0 0 1-2 2h-5v-7h-4v7H5a2 2 0 0 1-2-2z",
  );
  expect(ICON_PATHS.tasksCheck).toBe("M8.5 13l2.2 2.2 4.8-5");
  expect(ICON_PATHS.tasksBody).toBe(
    "M4 8a4 4 0 0 1 4-4h8a4 4 0 0 1 4 4v9a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4z",
  );
  expect(ICON_PATHS.tasksClip).toBe("M8 6a1.5 1.5 0 0 1 1.5-1.5h5A1.5 1.5 0 0 1 16 6v1.5H8z");
  expect(ICON_PATHS.chat).toBe(
    "M5 17.8A8.6 8.6 0 0 1 2.7 12C2.7 6.9 6.8 3 12 3s9.3 3.9 9.3 9S17 21 12 21c-1.4 0-2.9-.3-4-.8L3.2 21Z",
  );
  expect(ICON_PATHS.chatDots).toBe("M8 12h.1m4 0h.1m4 0h.1");
  expect(ICON_PATHS.laptop).toBe(
    "M4 4h11a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
  );
  expect(ICON_PATHS.laptopStand).toBe("M9 17v3m-4 0h7");
  expect(ICON_PATHS.phone).toBe(
    "M15.7 9h4.6a1.7 1.7 0 0 1 1.7 1.7v8.6a1.7 1.7 0 0 1-1.7 1.7h-4.6a1.7 1.7 0 0 1-1.7-1.7v-8.6A1.7 1.7 0 0 1 15.7 9z",
  );
  expect(ICON_PATHS.phoneDot).toBe("M17.5 18.5h1");
  expect(ICON_PATHS.meBody).toBe("M4.4 21v-1.3c0-3.7 3-5.7 7.6-5.7s7.6 2 7.6 5.7V21Z");
  expect(ICON_PATHS.mute).toContain("M3 3l18 18");

  const paw = recordingCanvas();
  drawPaw(paw.cx, 19, "#ffbe84", TestPath as any);
  expect(paw.calls.filter((c) => c.op === "ellipse")).toHaveLength(4);
  expect(paw.calls.filter((c) => c.op === "fill").map((c) => c.color)).toContain("#ffbe84");
  expect(paw.calls.some((c) => c.d === PAW_PAD)).toBe(true);
});
