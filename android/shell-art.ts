export const ICON_PATHS = {
  home: "m3 10 9-7.4 9 7.4v9a2 2 0 0 1-2 2h-5v-7h-4v7H5a2 2 0 0 1-2-2z",
  tasksBody:
    "M4 8a4 4 0 0 1 4-4h8a4 4 0 0 1 4 4v9a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4z",
  tasksClip:
    "M8 6a1.5 1.5 0 0 1 1.5-1.5h5A1.5 1.5 0 0 1 16 6v1.5H8z",
  tasksCheck: "M8.5 13l2.2 2.2 4.8-5",
  chat: "M5 17.8A8.6 8.6 0 0 1 2.7 12C2.7 6.9 6.8 3 12 3s9.3 3.9 9.3 9S17 21 12 21c-1.4 0-2.9-.3-4-.8L3.2 21Z",
  chatDots: "M8 12h.1m4 0h.1m4 0h.1",
  laptop:
    "M4 4h11a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
  laptopStand: "M9 17v3m-4 0h7",
  phone:
    "M15.7 9h4.6a1.7 1.7 0 0 1 1.7 1.7v8.6a1.7 1.7 0 0 1-1.7 1.7h-4.6a1.7 1.7 0 0 1-1.7-1.7v-8.6A1.7 1.7 0 0 1 15.7 9z",
  phoneDot: "M17.5 18.5h1",
  meBody: "M4.4 21v-1.3c0-3.7 3-5.7 7.6-5.7s7.6 2 7.6 5.7V21Z",
  mute:
    "M3 3l18 18M9 5a3 3 0 0 1 6 0v6M9 10v2a3 3 0 0 0 5 2M5 11a7 7 0 0 0 12 5M19 11v1M12 18v4M9 22h6",
} as const;

export const PAW_PAD =
  "M8 20Q16 8 24 20C30 27 25 31 19 29Q16 28 13 29C6 31 2 26 8 20Z";

export const FACE_PATHS = {
  tail:
    "M262 305C308 288 268 232 314 215c22-8 29 18 12 26-14 7 6 50-28 74",
  tailMarks: "m294 255 23 3m-23 12 21 5",
  body: "M131 346C126 299 147 241 205 241 265 243 297 279 287 348",
  belly: "M165 343q4-68 44-64t49 64",
  scarfLeft:
    "M162 269q-36 5-58 25l14-1-3 14q38-13 53-31",
  scarf: "M142 245q55 28 126-4l-4 23q-39 30-113 4Z",
  scarfStitch: "m172 265 6 5m55-2 6-6",
  head:
    "M129 205c1-15-1-48 9-55 8-6 30 11 43 23q23-6 49 0c17-19 35-31 43-27 9 5 11 40 10 59 20 44-18 63-74 64-66 2-99-20-80-64Z",
  innerEars: "m140 187 1-22q2-5 21 13m86 0q17-20 20-18l4 25",
  forehead: "M190 174q7 17 13 0m6 0q8 21 16 1",
  innerWhiskers:
    "M124 221l16 7m-13 5 14 4m146-17-15 7m12 6-13 3",
  muzzle:
    "M142 248c8-18 34-10 48-22q17-12 30 0c18 14 36 0 50 21-19 26-100 28-128 1",
  nose: "M200 221q6-5 12 0l-6 6Z",
  mouth: "M205 226q-7 12-14 3m14-3q9 12 15 2",
  outerWhiskers:
    "m135 228-22-6m21 14-24 4m170-13 21-8m-21 16 23 4",
  arm:
    "M153 286q-5 21-23 8c-13-6-30-26-33-43-4-24 30-24 33-3l3 11",
  pawPad:
    "M98 256c-6-22 9-23 16-23 10-1 16 7 16 17-1 14-29 14-32 6",
  pawOutline: "M98 254c-4-22 11-22 16-22 10 0 16 8 16 17",
  bodyLine: "M243 289q-3 18 22 19",
} as const;

type PathCtor = new (d: string) => any;

export function drawPaw(
  cx: any,
  size: number,
  color: string,
  PathCtor: PathCtor,
) {
  cx.save();
  cx.scale(size / 32, size / 32);
  cx.translate(16, 16);
  cx.rotate((-12 * Math.PI) / 180);
  cx.translate(-16, -16);
  cx.fillStyle = color;
  cx.ellipse(5, 13, 3.4, 4.8, (-24 * Math.PI) / 180, 0, Math.PI * 2);
  cx.fill();
  cx.ellipse(12.4, 7.5, 3.45, 5.3, (-9 * Math.PI) / 180, 0, Math.PI * 2);
  cx.fill();
  cx.ellipse(21, 8, 3.5, 5, (9 * Math.PI) / 180, 0, Math.PI * 2);
  cx.fill();
  cx.ellipse(27, 14, 3.3, 4.7, (27 * Math.PI) / 180, 0, Math.PI * 2);
  cx.fill();
  cx.fill(new PathCtor(PAW_PAD));
  cx.restore();
}

export function drawBrandFace(
  cx: any,
  brandColor: string,
  PathCtor: PathCtor,
) {
  const path = (key: keyof typeof FACE_PATHS) => new PathCtor(FACE_PATHS[key]);
  const fill = (paint: any, color: string) => {
    cx.fillStyle = color;
    cx.fill(paint);
  };
  const stroke = (paint: any, color: string, width: number) => {
    cx.strokeStyle = color;
    cx.lineWidth = width;
    cx.stroke(paint);
  };
  const paint = (paint: any, color: string, width = 3.4) => {
    fill(paint, color);
    stroke(paint, "#452a1e", width);
  };

  cx.save();
  cx.fillStyle = "#ffdda5";
  cx.beginPath();
  cx.roundRect(0, 0, 35, 35, 13);
  cx.fill();

  const scale = 35 / 206;
  cx.translate(0, (35 - 165 * scale) / 2);
  cx.scale(scale, scale);
  cx.translate(-112, -151);
  cx.translate(13, 20);
  cx.lineCap = "round";
  cx.lineJoin = "round";
  cx.lineWidth = 3.4;
  cx.strokeStyle = "#452a1e";

  paint(path("tail"), "#f38a37");
  stroke(path("tailMarks"), "#b34c23", 6);
  paint(path("body"), "#f99238");
  fill(path("belly"), "#ffeccc");
  paint(path("scarfLeft"), "#5a8bb9");
  paint(path("scarf"), "#538ac0");
  stroke(path("scarfStitch"), "#f6e8c9", 4);

  cx.save();
  cx.translate(206, 217);
  cx.rotate((-6 * Math.PI) / 180);
  cx.translate(-206, -217);
  paint(path("head"), "#ff9a41");
  paint(path("innerEars"), "#ffba88", 2.3);
  fill(path("forehead"), "#cb5e2c");
  stroke(path("innerWhiskers"), "#b85625", 4.5);
  fill(path("muzzle"), "#fff1cd");
  cx.fillStyle = "#3b291e";
  cx.beginPath();
  cx.ellipse(168, 216, 5.2, 7.8, 0, 0, Math.PI * 2);
  cx.fill();
  cx.beginPath();
  cx.ellipse(243, 216, 5.2, 7.8, 0, 0, Math.PI * 2);
  cx.fill();
  fill(path("nose"), "#3b291e");
  stroke(path("mouth"), "#452a1e", 2.5);
  cx.fillStyle = brandColor;
  cx.beginPath();
  cx.ellipse(158, 231, 10.5, 5.5, 0, 0, Math.PI * 2);
  cx.fill();
  cx.beginPath();
  cx.ellipse(251, 231, 10.5, 5.5, 0, 0, Math.PI * 2);
  cx.fill();
  stroke(path("outerWhiskers"), "#452a1e", 2.3);
  cx.restore();

  paint(path("arm"), "#ff9942");
  fill(path("pawPad"), "#ffe9c2");
  stroke(path("pawOutline"), "#452a1e", 3.4);
  cx.fillStyle = "#e77d54";
  cx.beginPath();
  cx.arc(107, 244, 2.5, 0, Math.PI * 2);
  cx.fill();
  cx.beginPath();
  cx.arc(114, 241, 2.7, 0, Math.PI * 2);
  cx.fill();
  cx.beginPath();
  cx.arc(121, 244, 2.5, 0, Math.PI * 2);
  cx.fill();
  cx.beginPath();
  cx.ellipse(115, 251, 6, 5, 0, 0, Math.PI * 2);
  cx.fill();
  stroke(path("bodyLine"), "#452a1e", 3.4);
  cx.restore();
}
