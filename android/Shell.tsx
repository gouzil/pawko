import { BackHandler } from "nsh/mobile";
import {
  Canvas,
  Path2D,
  Scroll,
  Text,
  View,
  effect,
  setColorScheme,
  token,
} from "nsh";
import { Shell } from "pawko/android";
import {
  ICON_PATHS,
  drawBrandFace,
  drawPaw,
} from "./shell-art";

type Tab = "home" | "tasks" | "conversation" | "devices" | "me";
type VoicePhase = "idle" | "listening" | "answering" | "muted" | "ended";
type IconName =
  | "search"
  | "moon"
  | "sun"
  | "fold"
  | "unfold"
  | "chevron"
  | "mic"
  | "mic-off"
  | "home"
  | "tasks"
  | "chat"
  | "devices"
  | "me"
  | "auto"
  | "up";

const state = await Shell.snapshot();

export function dispatch(action: string) {
  void Shell.dispatch(action);
}

function phaseLabel(phase: VoicePhase) {
  if (phase === "answering") return "正在回答";
  if (phase === "muted") return "已静音";
  if (phase === "ended") return "已结束";
  if (phase === "idle") return "语音未连接";
  return "正在听";
}

function phaseColor(phase: VoicePhase) {
  if (phase === "answering") return token("green");
  if (phase === "muted" || phase === "ended" || phase === "idle") return token("text2");
  return token("orange");
}

function phaseTone(phase: VoicePhase) {
  if (phase === "answering") return token("softgreen");
  if (phase === "muted" || phase === "ended" || phase === "idle") return token("chip");
  return token("tint");
}

const paths = {
  chevron: new Path2D("M9 6l6 6-6 6"),
  chevronUp: new Path2D("M6 15l6-6 6 6"),
  chevronDown: new Path2D("M6 9l6 6 6-6"),
  moon: new Path2D("M20.8 14A9.4 9.4 0 0 1 10 3a9.3 9.3 0 1 0 10.8 11Z"),
  home: new Path2D(ICON_PATHS.home),
  tasksBody: new Path2D(ICON_PATHS.tasksBody),
  tasksClip: new Path2D(ICON_PATHS.tasksClip),
  tasksCheck: new Path2D(ICON_PATHS.tasksCheck),
  chat: new Path2D(ICON_PATHS.chat),
  chatDots: new Path2D(ICON_PATHS.chatDots),
  laptop: new Path2D(ICON_PATHS.laptop),
  laptopStand: new Path2D(ICON_PATHS.laptopStand),
  phone: new Path2D(ICON_PATHS.phone),
  phoneDot: new Path2D(ICON_PATHS.phoneDot),
  meBody: new Path2D(ICON_PATHS.meBody),
  mute: new Path2D(ICON_PATHS.mute),
  up: new Path2D("M5 19 19 5H7m12 0v12"),
  mic: new Path2D("M5 11.5a7 7 0 0 0 14 0M12 19v3"),
};

function Icon(props: {
  name: IconName;
  size?: number;
  color?: string;
  fill?: string;
  strokeWidth?: number;
  testID?: string;
}) {
  const size = props.size ?? 21;
  const color = props.color ?? token("text2");
  return (
    <Canvas
      testID={props.testID}
      style={{ width: size, height: size }}
      draw={(cx) => {
        cx.save();
        cx.scale(size / 24, size / 24);
        cx.strokeStyle = color;
        cx.fillStyle = color;
        cx.lineWidth = props.strokeWidth ?? 1.75;
        cx.lineCap = "round";
        cx.lineJoin = "round";
        if (props.name === "search") {
          cx.beginPath();
          cx.arc(10.5, 10.5, 7, 0, Math.PI * 2);
          cx.moveTo(16, 16);
          cx.lineTo(21.2, 21.2);
          cx.stroke();
        } else if (props.name === "sun") {
          cx.beginPath();
          cx.arc(12, 12, 4.2, 0, Math.PI * 2);
          cx.moveTo(12, 2);
          cx.lineTo(12, 4);
          cx.moveTo(12, 20);
          cx.lineTo(12, 22);
          cx.moveTo(2, 12);
          cx.lineTo(4, 12);
          cx.moveTo(20, 12);
          cx.lineTo(22, 12);
          cx.moveTo(5, 5);
          cx.lineTo(6.3, 6.3);
          cx.moveTo(17.7, 17.7);
          cx.lineTo(19, 19);
          cx.moveTo(5, 19);
          cx.lineTo(6.3, 17.7);
          cx.moveTo(17.7, 6.3);
          cx.lineTo(19, 5);
          cx.stroke();
        } else if (props.name === "mic") {
          cx.beginPath();
          cx.roundRect(8.5, 2, 7, 13, 3.5);
          cx.stroke();
          cx.stroke(paths.mic);
        } else if (props.name === "mic-off") {
          cx.stroke(paths.mute);
        } else if (props.name === "auto") {
          cx.beginPath();
          cx.roundRect(3, 5, 17, 16, 3);
          cx.stroke();
          cx.beginPath();
          cx.moveTo(8, 3);
          cx.lineTo(8, 7);
          cx.moveTo(15, 3);
          cx.lineTo(15, 7);
          cx.moveTo(3, 10);
          cx.lineTo(13, 10);
          cx.stroke();
          cx.fillStyle = token("cardP");
          cx.beginPath();
          cx.arc(17, 16.5, 5, 0, Math.PI * 2);
          cx.fill();
          cx.strokeStyle = color;
          cx.beginPath();
          cx.arc(17, 16.5, 5, 0, Math.PI * 2);
          cx.moveTo(17, 14);
          cx.lineTo(17, 16.5);
          cx.lineTo(18.5, 17.5);
          cx.stroke();
        } else if (props.name === "devices") {
          if (props.fill) {
            cx.fillStyle = props.fill;
            cx.fill(paths.laptop);
          }
          cx.stroke(paths.laptop);
          cx.stroke(paths.laptopStand);
          cx.fillStyle = token("paper");
          cx.fill(paths.phone);
          cx.stroke(paths.phone);
          cx.stroke(paths.phoneDot);
        } else if (props.name === "chat") {
          if (props.fill) {
            cx.fillStyle = props.fill;
            cx.fill(paths.chat);
          }
          cx.stroke(paths.chat);
          cx.lineWidth = 2.5;
          cx.stroke(paths.chatDots);
        } else if (props.name === "moon") {
          cx.stroke(paths.moon);
        } else if (props.name === "chevron") {
          cx.stroke(paths.chevron);
        } else if (props.name === "fold") {
          cx.stroke(paths.chevronUp);
        } else if (props.name === "unfold") {
          cx.stroke(paths.chevronDown);
        } else if (props.name === "home") {
          if (props.fill) {
            cx.fillStyle = props.fill;
            cx.fill(paths.home);
          }
          cx.stroke(paths.home);
        } else if (props.name === "tasks") {
          if (props.fill) {
            cx.fillStyle = props.fill;
            cx.fill(paths.tasksBody);
          }
          cx.stroke(paths.tasksBody);
          cx.fillStyle = token("paper");
          cx.fill(paths.tasksClip);
          cx.stroke(paths.tasksClip);
          cx.stroke(paths.tasksCheck);
        } else if (props.name === "me") {
          if (props.fill) {
            cx.fillStyle = props.fill;
            cx.beginPath();
            cx.arc(12, 7.6, 4.1, 0, Math.PI * 2);
            cx.fill();
            cx.fill(paths.meBody);
          }
          cx.beginPath();
          cx.arc(12, 7.6, 4.1, 0, Math.PI * 2);
          cx.stroke();
          cx.stroke(paths.meBody);
        } else if (props.name === "up") {
          cx.stroke(paths.up);
        }
        cx.restore();
      }}
    />
  );
}

function BrandFace() {
  return (
    <Canvas
      testID="brand-face"
      style={{
        width: 35,
        height: 35,
        borderRadius: 13,
        backgroundColor: "#ffdda5",
      }}
      draw={(cx) => {
        drawBrandFace(cx, Path2D);
      }}
    />
  );
}

function Wave(props: { color: string; height?: number; count?: number; testID?: string }) {
  const bars = [8, 15, 22, 12, 18, 10, 14];
  const count = props.count ?? bars.length;
  return (
    <View
      testID={props.testID}
      style={{
        height: props.height ?? 24,
        flexDirection: "row",
        alignItems: "center",
        gap: 2.4,
      }}
    >
      {bars.slice(0, count).map((height) => (
        <View
          style={{
            width: 2.6,
            height,
            borderRadius: 3,
            backgroundColor: props.color,
          }}
        />
      ))}
    </View>
  );
}

export function PressButton(props: {
  label: string;
  onPress: () => void;
  testID?: string;
  children: any;
  style?: any;
  activeStyle?: any;
}) {
  return (
    <View
      testID={props.testID}
      role="button"
      accessibilityLabel={props.label}
      onPress={props.onPress}
      activeStyle={props.activeStyle ?? { opacity: 0.62 }}
      style={props.style}
    >
      {props.children}
    </View>
  );
}

function IconButton(props: {
  label: string;
  name: IconName;
  onPress: () => void;
  testID?: string;
}) {
  return (
    <PressButton
      testID={props.testID}
      label={props.label}
      onPress={props.onPress}
      style={{
        width: 37,
        height: 37,
        borderRadius: 19,
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      <Icon name={props.name} size={20} color={token("text2")} />
    </PressButton>
  );
}

function VoiceStaticBar(props: { testID: string; iconTestID: string; text: string }) {
  return (
    <View
      testID={props.testID}
      style={{
        height: token("voice-height"),
        marginHorizontal: 15,
        marginTop: 3,
        marginBottom: 5,
        borderRadius: token("radius-voice"),
        backgroundColor: token("cardP"),
        borderWidth: 1,
        borderColor: token("line"),
        flexDirection: "row",
        alignItems: "center",
        paddingHorizontal: 12,
        gap: 8,
      }}
    >
      <Icon testID={props.iconTestID} name="mic-off" size={17} color={token("text2")} />
      <Text style={{ fontSize: 13, fontWeight: "550", color: token("text2") }}>
        {props.text}
      </Text>
    </View>
  );
}

function VoiceBar() {
  const current = () => state();
  const phase = () => current().voicePhase as VoicePhase;
  const color = () => phaseColor(phase());
  const off = () => phase() === "muted";
  return (
    <View
      testID="voice-bar"
      style={{
        height: token("voice-height"),
        marginHorizontal: 15,
        marginTop: 3,
        marginBottom: 5,
        borderRadius: token("radius-voice"),
        backgroundColor: token("cardP"),
        borderWidth: 1,
        borderColor: token("line"),
        flexDirection: "row",
        alignItems: "center",
        paddingLeft: 6,
        paddingRight: 3,
      }}
    >
      <PressButton
        testID="voice-fold"
        label="收起语音控制"
        onPress={() => dispatch("voice.fold")}
        style={{
          width: 38,
          height: 39,
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Icon name="fold" size={15} color={token("text2")} />
        <Text style={{ fontSize: 11, lineHeight: 14, color: token("text2"), fontWeight: "550" }}>
          收起
        </Text>
      </PressButton>
      <View
        style={{
          flex: 1,
          minWidth: 0,
          flexDirection: "row",
          alignItems: "center",
          gap: 6,
          paddingLeft: 2,
        }}
      >
        {off() ? (
          <Icon name="mic-off" size={18} color={color()} />
        ) : (
          <Wave testID="voice-wave" color={color()} height={22} count={7} />
        )}
        <Text
          testID={phase() === "answering" ? "voice-answer" : "voice-status"}
          style={{ fontSize: 12.5, fontWeight: "650", color: color() }}
        >
          {phaseLabel(phase())}
        </Text>
      </View>
      {phase() === "answering" ? (
        <PressButton
          testID="voice-interrupt"
          label="打断"
          onPress={() => dispatch("voice.interrupt")}
          style={{
            minWidth: 40,
            height: 34,
            paddingHorizontal: 6,
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <Text style={{ fontSize: 12.5, fontWeight: "600", color: token("orange") }}>打断</Text>
        </PressButton>
      ) : null}
      <PressButton
        testID={off() ? "voice-resume" : "voice-mute"}
        label={off() ? "继续" : "静音"}
        onPress={() => dispatch(off() ? "voice.resume" : "voice.mute")}
        style={{
          minWidth: 37,
          height: 40,
          paddingHorizontal: 7,
          borderRadius: 14,
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "center",
          gap: 3,
        }}
      >
        {off() ? null : (
          <Icon
            testID="voice-mute-icon"
            name="mic-off"
            size={15}
            color={token("ink")}
          />
        )}
        <Text style={{ fontSize: 13, fontWeight: "550", color: token("ink") }}>
          {off() ? "继续" : "静音"}
        </Text>
      </PressButton>
      <PressButton
        testID="voice-end"
        label="结束语音"
        onPress={() => dispatch("voice.end")}
        style={{
          minWidth: 42,
          height: 34,
          marginHorizontal: 2,
          paddingHorizontal: 6,
          borderRadius: 12,
          backgroundColor: token("rose"),
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Text style={{ fontSize: 13, fontWeight: "570", color: token("red") }}>
          结束
        </Text>
      </PressButton>
    </View>
  );
}

function VoicePill() {
  const current = () => state();
  const phase = () => current().voicePhase as VoicePhase;
  const color = () => phaseColor(phase());
  return (
    <PressButton
      testID="voice-pill"
      label={`展开语音控制，${phaseLabel(phase())}`}
      onPress={() => dispatch("voice.unfold")}
      style={{
        height: 35,
        borderRadius: 25,
        paddingLeft: 11,
        paddingRight: 10,
        flexDirection: "row",
        alignItems: "center",
        gap: 6,
        backgroundColor: phaseTone(phase()),
      }}
    >
      {phase() === "muted" ? (
        <Icon name="mic-off" size={16} color={color()} />
      ) : (
        <Wave testID="pill-wave" color={color()} height={22} count={7} />
      )}
      <Text
        testID={phase() === "answering" ? "voice-answer" : "voice-pill-status"}
        style={{ fontSize: 13, fontWeight: "650", color: color() }}
      >
        {phaseLabel(phase())}
      </Text>
      <Icon name="unfold" size={14} color={color()} />
    </PressButton>
  );
}

function TopBar() {
  const current = () => state();
  const phase = () => current().voicePhase as VoicePhase;
  const dark = () => current().appearance === "dark";
  return (
    <View
      testID="top-bar"
      style={{
        height: 51,
        flexDirection: "row",
        alignItems: "center",
        paddingLeft: 17,
        paddingRight: 14,
        paddingBottom: 3,
        gap: 4,
      }}
    >
      <View
        style={{
          flex: 1,
          minWidth: 0,
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
        }}
      >
        <BrandFace />
        <Text
          testID="brand-text"
          style={{
            fontSize: token("text-brand"),
            lineHeight: 27,
            fontWeight: "780",
            letterSpacing: -0.9,
            color: token("ink"),
          }}
        >
          Pawko
        </Text>
        {current().voiceFolded && phase() !== "ended" && phase() !== "idle" ? (
          <VoicePill />
        ) : null}
      </View>
      <IconButton
        testID="search-button"
        label="搜索聊天和任务"
        name="search"
        onPress={() => {}}
      />
      <IconButton
        testID="appearance-button"
        label={dark() ? "切换到浅色外观" : "切换到深色外观"}
        name={dark() ? "sun" : "moon"}
        onPress={() => {
          setColorScheme(dark() ? "light" : "dark");
          dispatch("appearance.toggle");
        }}
      />
    </View>
  );
}

function SectionHead(props: { title: string }) {
  return (
    <View
      style={{
        minHeight: 34,
        paddingTop: 9,
        paddingBottom: 6,
        paddingHorizontal: 3,
        justifyContent: "center",
      }}
    >
      <Text style={{ fontSize: 14.5, fontWeight: "655", color: token("ink") }}>{props.title}</Text>
    </View>
  );
}

function EmptyRow(props: { testID: string; text: string }) {
  return (
    <View
      testID={props.testID}
      style={{
        minHeight: 57,
        paddingHorizontal: 13,
        flexDirection: "row",
        alignItems: "center",
        gap: 9,
      }}
    >
      <View style={{ width: 16, alignItems: "center", justifyContent: "center" }}>
        <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: token("lite") }} />
      </View>
      <Text style={{ fontSize: 13.5, color: token("text2") }}>{props.text}</Text>
    </View>
  );
}

function AutomationRow() {
  return (
    <PressButton
      testID="automation"
      label="自动化"
      onPress={() => {}}
      style={{
        minHeight: 53,
        paddingHorizontal: 13,
        flexDirection: "row",
        alignItems: "center",
        gap: 11,
      }}
    >
      <View
        testID="automation-icon-box"
        style={{
          width: 37,
          height: 39,
          borderRadius: 11,
          backgroundColor: token("tint"),
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Icon
          testID="automation-icon"
          name="auto"
          size={21}
          color={token("orange")}
        />
      </View>
      <View style={{ flex: 1, minWidth: 0 }}>
        <Text style={{ fontSize: 14.5, fontWeight: "575", color: token("ink") }}>自动化</Text>
        <Text style={{ marginTop: 1, fontSize: 12, color: token("text2"), numberOfLines: 1 }}>
          尚未同步自动化状态
        </Text>
      </View>
      <Icon name="chevron" size={15} color={token("lite")} />
    </PressButton>
  );
}

function Home() {
  const current = () => state();
  return (
    <>
      <TopBar />
      {current().voicePhase === "idle" ? (
        <VoiceStaticBar testID="voice-bar" iconTestID="voice-idle-icon" text="语音未连接" />
      ) : current().voicePhase === "ended" ? (
        <VoiceStaticBar testID="voice-ended-bar" iconTestID="voice-ended-icon" text="语音已结束" />
      ) : !current().voiceFolded ? (
        <VoiceBar />
      ) : null}
      <Scroll
        testID="home-scroll"
        scrollbar={false}
        style={{ flex: 1 }}
        contentStyle={{ paddingHorizontal: 16, paddingBottom: 6 }}
      >
        <View testID="home-content">
          <SectionHead title="等你确认" />
          <View
            testID="pending-card"
            style={{
              borderRadius: token("radius-card"),
              backgroundColor: token("cardP"),
              overflow: "hidden",
            }}
          >
            <EmptyRow testID="pending-empty" text="尚未同步待确认事项" />
          </View>

          <SectionHead title="正在做" />
          <View
            testID="active-card"
            style={{
              borderRadius: token("radius-card"),
              backgroundColor: token("cardP"),
              overflow: "hidden",
            }}
          >
            <EmptyRow testID="active-empty" text="尚未同步进行中的任务" />
          </View>

          <SectionHead title="设备" />
          <View
            testID="device-card"
            style={{
              borderRadius: token("radius-card"),
              backgroundColor: token("cardP"),
              overflow: "hidden",
            }}
          >
            <EmptyRow testID="device-empty" text="尚未同步设备状态" />
          </View>

          <View style={{ height: 12 }} />
          <View
            testID="automation-card"
            style={{
              borderRadius: token("radius-card"),
              backgroundColor: token("cardP"),
              overflow: "hidden",
            }}
          >
            <AutomationRow />
          </View>
        </View>
      </Scroll>
    </>
  );
}

const MAP_BLOCKS = new Path2D("M0 0H88V68H0Z");
const MAP_PARK_A = new Path2D("M222 115 329 85 354 164 275 229 211 211Z");
const MAP_PARK_B = new Path2D("M26 270 115 232 127 278 55 331Z");
const MAP_PARK_C = new Path2D("M263 315 389 261V345L331 381Z");
const MAP_BAY = new Path2D(
  "M-8 436C120 406 116 552 258 470Q344 419 416 453V820H0Z",
);
const MAP_ROADS = new Path2D(
  "M-5 112 113 411 217 366 257 465M391 329 88 448M-6 282 391 122",
);
const MAP_COAST = new Path2D(
  "M-20 418Q54 393 114 452T240 469Q330 412 402 438",
);

function MapArt() {
  return (
    <Canvas
      style={{ position: "absolute", left: 0, right: 0, top: 0, bottom: 0 }}
      draw={(cx, { width, height }) => {
        cx.save();
        cx.scale(width / 390, height / 820);
        cx.fillStyle = "#ebe7dd";
        cx.fillRect(0, 0, 390, 820);

        cx.save();
        cx.translate(195, 410);
        cx.rotate((-22 * Math.PI) / 180);
        cx.translate(-195, -410);
        for (let y = -110; y < 900; y += 68) {
          for (let x = -160; x < 550; x += 88) {
            cx.save();
            cx.translate(x, y);
            cx.fillStyle = "#eee8dd";
            cx.fill(MAP_BLOCKS);
            cx.strokeStyle = "#ffffff";
            cx.lineWidth = 5;
            cx.stroke(MAP_BLOCKS);
            cx.beginPath();
            cx.moveTo(0, 35);
            cx.lineTo(88, 35);
            cx.moveTo(25, 0);
            cx.lineTo(25, 35);
            cx.moveTo(67, 35);
            cx.lineTo(67, 68);
            cx.lineWidth = 3;
            cx.stroke();
            cx.restore();
          }
        }
        cx.restore();

        cx.fillStyle = "#c4dec3";
        cx.fill(MAP_PARK_A);
        cx.fill(MAP_PARK_B);
        cx.fill(MAP_PARK_C);
        cx.fillStyle = "#a2cfdc";
        cx.fill(MAP_BAY);
        cx.strokeStyle = "#ffffff";
        cx.lineWidth = 12;
        cx.lineCap = "round";
        cx.lineJoin = "round";
        cx.stroke(MAP_ROADS);
        cx.strokeStyle = "#ffe099";
        cx.lineWidth = 10;
        cx.stroke(MAP_COAST);
        cx.restore();
      }}
    />
  );
}

function FloatingPaw() {
  const current = () => state();
  const phase = () => current().voicePhase as VoicePhase;
  const expanded = () => current().pawExpanded;
  const off = () => phase() === "muted";
  if (phase() === "idle" || phase() === "ended") return null;
  return (
    <View
      testID="floating-paw"
      style={{
        position: "absolute",
        top: 80,
        right: 9,
        minHeight: 42,
        borderRadius: 24,
        paddingHorizontal: 9,
        flexDirection: "row",
        alignItems: "center",
        gap: 5,
        backgroundColor: "#26252a",
        boxShadow: "0 3px 14px rgba(19, 24, 30, 0.2)",
      }}
    >
      <PressButton
        testID="paw-toggle"
        label="展开或收起语音控制"
        onPress={() => dispatch("paw.toggle")}
        style={{
          height: 42,
          flexDirection: "row",
          alignItems: "center",
          gap: 5,
        }}
      >
        <Canvas
          testID="paw-icon"
          style={{ width: 19, height: 19 }}
          draw={(cx) => drawPaw(cx, 19, "#ffbe84", Path2D)}
        />
        {off() ? (
          <Icon name="mic-off" size={18} color="#fff4e1" />
        ) : (
          <Wave testID="paw-wave" color="#ffac6a" height={22} count={7} />
        )}
        <Text
          testID={phase() === "answering" ? "voice-answer" : "paw-status"}
          style={{ fontSize: 12, color: "#fff4e1", fontWeight: "550" }}
        >
          {phaseLabel(phase())}
        </Text>
      </PressButton>
      {expanded() ? (
        <>
          {phase() === "answering" ? (
            <PressButton
              testID="paw-interrupt"
              label="打断"
              onPress={() => dispatch("voice.interrupt")}
              style={{
                height: 42,
                marginLeft: 4,
                paddingLeft: 9,
                paddingRight: 9,
                borderLeftWidth: 1,
                borderLeftColor: "rgba(255,255,255,0.21)",
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <Text style={{ fontSize: 13, color: "#ffffff" }}>打断</Text>
            </PressButton>
          ) : null}
          <PressButton
            testID="paw-mute"
            label={off() ? "继续" : "静音"}
            onPress={() => dispatch(off() ? "voice.resume" : "voice.mute")}
            style={{
              height: 42,
              marginLeft: 4,
              paddingLeft: 9,
              paddingRight: 9,
              borderLeftWidth: 1,
              borderLeftColor: "rgba(255,255,255,0.21)",
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <Text style={{ fontSize: 13, color: "#ffffff" }}>{off() ? "继续" : "静音"}</Text>
          </PressButton>
          <PressButton
            testID="paw-end"
            label="结束语音"
            onPress={() => dispatch("voice.end")}
            style={{
              height: 42,
              marginLeft: 4,
              paddingLeft: 9,
              paddingRight: 9,
              borderLeftWidth: 1,
              borderLeftColor: "rgba(255,255,255,0.21)",
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <Text style={{ fontSize: 13, color: "#ffc3ba" }}>结束</Text>
          </PressButton>
          <PressButton
            testID="paw-hide"
            label="隐藏悬浮猫爪"
            onPress={() => dispatch("paw.hide")}
            style={{
              height: 42,
              marginLeft: 4,
              paddingLeft: 9,
              paddingRight: 9,
              borderLeftWidth: 1,
              borderLeftColor: "rgba(255,255,255,0.21)",
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <Text style={{ fontSize: 13, color: "#e4dfdc" }}>隐藏</Text>
          </PressButton>
        </>
      ) : null}
    </View>
  );
}

function MapView() {
  const current = () => state();
  const phase = () => current().voicePhase as VoicePhase;
  return (
    <View testID="map" style={{ flex: 1, backgroundColor: "#ebe7dd", overflow: "hidden" }}>
      <MapArt />
      <View
        testID="map-search"
        style={{
          position: "absolute",
          top: 17,
          left: 15,
          right: 15,
          height: 52,
          borderRadius: 26,
          backgroundColor: "#ffffff",
          boxShadow: "0 3px 11px rgba(20, 49, 34, 0.09)",
          flexDirection: "row",
          alignItems: "center",
          paddingHorizontal: 16,
          gap: 11,
        }}
      >
        <Icon name="search" size={20} color="#26342e" />
        <Text style={{ flex: 1, fontSize: 15, color: token("lite") }}>搜索目的地</Text>
      </View>
      {current().pawVisible && phase() !== "ended" && phase() !== "idle" ? (
        <FloatingPaw />
      ) : null}
      <View
        testID="route-card"
        style={{
          position: "absolute",
          left: 0,
          right: 0,
          bottom: 0,
          paddingTop: 18,
          paddingHorizontal: 21,
          paddingBottom: 43,
          borderTopLeftRadius: 25,
          borderTopRightRadius: 25,
          backgroundColor: "#ffffff",
          boxShadow: "0 -3px 13px rgba(38, 52, 38, 0.08)",
        }}
      >
        <View
          style={{
            width: 35,
            height: 4,
            borderRadius: 4,
            backgroundColor: "#dddddd",
            alignSelf: "center",
            marginBottom: 18,
          }}
        />
        <View style={{ marginBottom: 9 }}>
          <Text style={{ fontSize: 18, fontWeight: "650", color: "#26342e" }}>尚未选择目的地</Text>
        </View>
        <View
          style={{
            paddingBottom: 16,
            borderBottomWidth: 1,
            borderBottomColor: "#e7edea",
          }}
        >
          <Text style={{ fontSize: 13, color: "#58635f" }}>路线信息尚未同步</Text>
        </View>
        <View
          testID="route-disabled"
          style={{
            marginTop: 14,
            height: 46,
            borderRadius: 22,
            backgroundColor: token("mapAction"),
            opacity: 0.45,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "center",
            gap: 6,
          }}
        >
          <Icon name="up" size={18} color="#ffffff" />
          <Text style={{ fontSize: 13.5, fontWeight: "570", color: "#ffffff" }}>开始导航</Text>
        </View>
      </View>
    </View>
  );
}

function Placeholder(props: {
  title: string;
  detail: string;
  action?: { label: string; testID: string; onPress: () => void };
}) {
  return (
    <View
      testID={`${props.title}-page`}
      style={{
        flex: 1,
        paddingHorizontal: 16,
        paddingTop: 10,
      }}
    >
      <Text style={{ fontSize: 21, fontWeight: "675", color: token("ink") }}>{props.title}</Text>
      <View
        style={{
          marginTop: 14,
          padding: 16,
          borderRadius: token("radius-card"),
          backgroundColor: token("cardP"),
        }}
      >
        <Text style={{ fontSize: 14, color: token("text2"), lineHeight: 21 }}>{props.detail}</Text>
        {props.action ? (
          <PressButton
            testID={props.action.testID}
            label={props.action.label}
            onPress={props.action.onPress}
            style={{
              marginTop: 14,
              height: 42,
              borderRadius: 14,
              backgroundColor: token("tint"),
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <Text style={{ fontSize: 13.5, fontWeight: "600", color: token("orange") }}>
              {props.action.label}
            </Text>
          </PressButton>
        ) : null}
      </View>
    </View>
  );
}

function SecondaryPage(props: { tab: Tab }) {
  if (props.tab === "tasks") {
    return (
      <Placeholder
        title="任务"
        detail="任务状态尚未同步。"
        action={{ label: "打开地图", testID: "open-map", onPress: () => dispatch("map.open") }}
      />
    );
  }
  if (props.tab === "conversation") {
    return <Placeholder title="对话" detail="语音对话和文字补充会在这里继续。" />;
  }
  if (props.tab === "devices") {
    return <Placeholder title="设备" detail="设备状态尚未同步。" />;
  }
  return <Placeholder title="我的" detail="外观、感知权限和持续语音设置会在这里管理。" />;
}

function BottomNav() {
  const current = () => state();
  const tabs: { id: Tab; label: string; icon: IconName }[] = [
    { id: "home", label: "首页", icon: "home" },
    { id: "tasks", label: "任务", icon: "tasks" },
    { id: "conversation", label: "对话", icon: "chat" },
    { id: "devices", label: "设备", icon: "devices" },
    { id: "me", label: "我的", icon: "me" },
  ];
  return (
    <View
      testID="bottom-nav"
      style={{
        height: token("nav-height"),
        flexDirection: "row",
        alignItems: "flex-start",
        justifyContent: "space-around",
        paddingTop: 5,
        paddingBottom: 21,
        borderTopWidth: 1,
        borderTopColor: token("line"),
        backgroundColor: token("paper"),
      }}
    >
      {tabs.map((tab) => {
        const selected = () => current().tab === tab.id;
        const color = () => (selected() ? token("orange") : token("text2"));
        return (
          <PressButton
            testID={`nav-${tab.id}`}
            label={tab.label}
            onPress={() => dispatch(`nav.${tab.id}`)}
            style={{
              width: 60,
              minHeight: 51,
              alignItems: "center",
              justifyContent: "center",
              gap: 4,
              borderRadius: 15,
            }}
          >
            <Icon
              testID={`nav-${tab.id}-icon`}
              name={tab.icon}
              size={21}
              color={color()}
              fill={selected() ? token("tint") : undefined}
              strokeWidth={selected() ? 2.1 : 1.75}
            />
            <Text
              style={{
                fontSize: 11,
                fontWeight: selected() ? "660" : "500",
                color: color(),
              }}
            >
              {tab.label}
            </Text>
          </PressButton>
        );
      })}
    </View>
  );
}

export function ShellView(props: { overlay?: any } = {}) {
  const current = () => state();
  effect(() => {
    if (current().mapOpen) {
      BackHandler.on("press", () => {
        dispatch("map.close");
        return true;
      });
    } else if (current().tab !== "home") {
      BackHandler.on("press", () => {
        dispatch("nav.home");
        return true;
      });
    }
  });
  return (
    <View
      testID="app-shell"
      style={{
        flex: 1,
        backgroundColor: token("paper"),
        paddingTop: "env(safe-area-inset-top)",
      }}
    >
      {current().mapOpen ? (
        <MapView />
      ) : (
        <>
          {current().tab === "home" ? (
            <Home />
          ) : (
            <>
              <TopBar />
              <SecondaryPage tab={current().tab as Tab} />
            </>
          )}
          <BottomNav />
        </>
      )}
      {props.overlay ?? null}
    </View>
  );
}
