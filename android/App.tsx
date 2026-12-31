import { BackHandler } from "nsh/mobile";
import {
  Canvas,
  Path2D,
  Scroll,
  Text,
  View,
  effect,
  mount,
  setColorScheme,
  token,
} from "nsh";
import { Shell } from "pawko/android";

type Tab = "home" | "tasks" | "conversation" | "devices" | "me";
type VoicePhase = "listening" | "answering" | "muted" | "ended";
type IconName =
  | "search"
  | "moon"
  | "sun"
  | "fold"
  | "unfold"
  | "chevron"
  | "chevron-up"
  | "back"
  | "arrow"
  | "mic"
  | "mic-off"
  | "pause"
  | "play"
  | "home"
  | "tasks"
  | "chat"
  | "devices"
  | "me"
  | "auto"
  | "route"
  | "spinner"
  | "up";

const state = await Shell.snapshot();

function dispatch(action: string) {
  void Shell.dispatch(action);
}

function clock(total: number) {
  const minutes = Math.floor(total / 60).toString().padStart(2, "0");
  const seconds = Math.floor(total % 60).toString().padStart(2, "0");
  return `${minutes}:${seconds}`;
}

function phaseLabel(phase: VoicePhase) {
  if (phase === "answering") return "正在回答";
  if (phase === "muted") return "已静音";
  if (phase === "ended") return "已结束";
  return "正在听";
}

function phaseColor(phase: VoicePhase) {
  if (phase === "answering") return token("green");
  if (phase === "muted" || phase === "ended") return token("text2");
  return token("orange");
}

function phaseTone(phase: VoicePhase) {
  if (phase === "answering") return token("softgreen");
  if (phase === "muted" || phase === "ended") return token("chip");
  return token("tint");
}

const paths = {
  chevron: new Path2D("M9 6l6 6-6 6"),
  chevronUp: new Path2D("M5 15l7-7 7 7"),
  back: new Path2D("M11 5 4 12l7 7M4 12h16"),
  arrow: new Path2D("M5 12h14M13 6l6 6-6 6"),
  moon: new Path2D("M20.8 14A9.4 9.4 0 0 1 10 3a9.3 9.3 0 1 0 10.8 11Z"),
  play: new Path2D("M7 4.5 19 12 7 19.5Z"),
  home: new Path2D("M3 11.5 12 3l9 8.5V21h-6v-6H9v6H3Z"),
  tasks: new Path2D("M8 4h8v3h4v13H4V7h4ZM8 4v3m8-3v3M8 12l1.5 1.5L12 11m-4 5 1.5 1.5L12 15m2-2h3m-3 4h3"),
  chat: new Path2D("M5 17.8A8.6 8.6 0 0 1 2.7 12C2.7 6.9 6.8 3 12 3s9.3 3.9 9.3 9S17 21 12 21c-1.4 0-2.9-.3-4-.8L3.2 21Z"),
  devices: new Path2D("M3 5h18v12H3zM8 21h8M12 17v4"),
  me: new Path2D("M4 21v-1a8 6 0 0 1 16 0v1M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0"),
  auto: new Path2D("M5 5h14v16H5zM8 3v4m8-4v4M5 10h14"),
  route: new Path2D("m2 5 7-2 6 2 7-2v16l-7 2-6-2-7 2zM9 3v16m6-14v16"),
  up: new Path2D("M5 19 19 5H7m12 0v12"),
  mic: new Path2D("M5 11.5a7 7 0 0 0 14 0M12 19v3"),
  fold: new Path2D("M5 15l7-7 7 7"),
};

function drawPaw(cx: any, size: number, color: string) {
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
  const pad = new Path2D("M8 20Q16 8 24 20C30 27 25 31 19 29Q16 28 13 29C6 31 2 26 8 20Z");
  cx.fill(pad);
  cx.restore();
}

function Icon(props: { name: IconName; size?: number; color?: string; strokeWidth?: number }) {
  const size = props.size ?? 21;
  const color = props.color ?? token("text2");
  return (
    <Canvas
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
        } else if (props.name === "mic" || props.name === "mic-off") {
          cx.beginPath();
          cx.roundRect(8.5, 2, 7, 13, 3.5);
          cx.stroke();
          cx.stroke(paths.mic);
          if (props.name === "mic-off") {
            cx.beginPath();
            cx.moveTo(4, 4);
            cx.lineTo(20, 20);
            cx.stroke();
          }
        } else if (props.name === "pause") {
          cx.beginPath();
          cx.moveTo(8.5, 5.5);
          cx.lineTo(8.5, 18.5);
          cx.moveTo(15.5, 5.5);
          cx.lineTo(15.5, 18.5);
          cx.lineWidth = 3;
          cx.stroke();
        } else if (props.name === "spinner") {
          cx.beginPath();
          cx.arc(12, 12, 7, 0.55, Math.PI * 2 - 0.2);
          cx.lineWidth = 2.5;
          cx.stroke();
        } else if (props.name === "auto") {
          cx.beginPath();
          cx.roundRect(3, 5, 17, 16, 3);
          cx.stroke();
          cx.stroke(paths.auto);
          cx.fillStyle = token("tint");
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
          cx.beginPath();
          cx.roundRect(4, 4, 16, 13, 1.8);
          cx.stroke();
          cx.beginPath();
          cx.moveTo(2, 18);
          cx.lineTo(22, 18);
          cx.lineTo(20, 20);
          cx.lineTo(4, 20);
          cx.closePath();
          cx.stroke();
        } else if (props.name === "chat") {
          cx.stroke(paths.chat);
          cx.beginPath();
          cx.arc(8, 12, 0.6, 0, Math.PI * 2);
          cx.arc(12, 12, 0.6, 0, Math.PI * 2);
          cx.arc(16, 12, 0.6, 0, Math.PI * 2);
          cx.fill();
        } else if (props.name === "play") {
          cx.fill(paths.play);
        } else if (props.name === "moon") {
          cx.stroke(paths.moon);
        } else if (props.name === "chevron") {
          cx.stroke(paths.chevron);
        } else if (props.name === "chevron-up" || props.name === "fold") {
          cx.stroke(paths.chevronUp);
        } else if (props.name === "unfold") {
          cx.save();
          cx.rotate(Math.PI);
          cx.translate(-24, -24);
          cx.stroke(paths.chevronUp);
          cx.restore();
        } else if (props.name === "back") {
          cx.stroke(paths.back);
        } else if (props.name === "arrow") {
          cx.stroke(paths.arrow);
        } else if (props.name === "home") {
          cx.stroke(paths.home);
        } else if (props.name === "tasks") {
          cx.stroke(paths.tasks);
        } else if (props.name === "me") {
          cx.stroke(paths.me);
        } else if (props.name === "route") {
          cx.stroke(paths.route);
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
      style={{ width: 35, height: 35, borderRadius: 13 }}
      draw={(cx) => {
        cx.fillStyle = "#ffdda5";
        cx.beginPath();
        cx.roundRect(0, 0, 35, 35, 13);
        cx.fill();
        cx.save();
        cx.translate(17.5, 18.5);
        cx.fillStyle = "#f28b37";
        cx.beginPath();
        cx.moveTo(-10, -5);
        cx.lineTo(-7, -14);
        cx.lineTo(-2, -7);
        cx.closePath();
        cx.fill();
        cx.beginPath();
        cx.moveTo(10, -5);
        cx.lineTo(7, -14);
        cx.lineTo(2, -7);
        cx.closePath();
        cx.fill();
        cx.beginPath();
        cx.ellipse(0, 1, 11.5, 9.5, 0, 0, Math.PI * 2);
        cx.fill();
        cx.fillStyle = "#ffba88";
        cx.beginPath();
        cx.moveTo(-8, -6);
        cx.lineTo(-6.5, -11);
        cx.lineTo(-4, -7);
        cx.closePath();
        cx.fill();
        cx.beginPath();
        cx.moveTo(8, -6);
        cx.lineTo(6.5, -11);
        cx.lineTo(4, -7);
        cx.closePath();
        cx.fill();
        cx.fillStyle = "#3b291e";
        cx.beginPath();
        cx.ellipse(-4.5, 0, 1.7, 2.4, 0, 0, Math.PI * 2);
        cx.fill();
        cx.beginPath();
        cx.ellipse(4.5, 0, 1.7, 2.4, 0, 0, Math.PI * 2);
        cx.fill();
        cx.fillStyle = "#fff1cd";
        cx.beginPath();
        cx.ellipse(0, 5, 6.2, 4.4, 0, 0, Math.PI * 2);
        cx.fill();
        cx.fillStyle = "#c95a2f";
        cx.beginPath();
        cx.moveTo(-1.5, 3);
        cx.lineTo(1.5, 3);
        cx.lineTo(0, 4.8);
        cx.closePath();
        cx.fill();
        cx.strokeStyle = "#b85625";
        cx.lineWidth = 1.2;
        cx.beginPath();
        cx.moveTo(-9, 4);
        cx.lineTo(-14, 3);
        cx.moveTo(-9, 6);
        cx.lineTo(-14, 7);
        cx.moveTo(9, 4);
        cx.lineTo(14, 3);
        cx.moveTo(9, 6);
        cx.lineTo(14, 7);
        cx.stroke();
        cx.restore();
      }}
    />
  );
}

function Wave(props: { color: string; height?: number; count?: number }) {
  const bars = [8, 15, 22, 12, 18, 10, 14];
  const count = props.count ?? bars.length;
  return (
    <View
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

function PressButton(props: {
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

function VoiceBar() {
  const current = () => state();
  const phase = () => current().voicePhase as VoicePhase;
  const color = () => phaseColor(phase());
  const off = () => phase() === "muted" || phase() === "ended";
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
          <Wave color={color()} height={22} count={6} />
        )}
        <Text
          testID={phase() === "answering" ? "voice-answer" : "voice-status"}
          style={{ fontSize: 12.5, fontWeight: "650", color: color() }}
        >
          {phaseLabel(phase())}
        </Text>
        <Text
          style={{
            fontSize: 11.5,
            color: token("text2"),
            fontVariant: ["tabular-nums"],
            numberOfLines: 1,
          }}
        >
          {clock(current().voiceElapsedSecs)}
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
          minWidth: 43,
          height: 40,
          paddingHorizontal: 6,
          borderRadius: 14,
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "center",
          gap: 4,
        }}
      >
        {off() ? null : <Icon name="mic" size={15} color={token("ink")} />}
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
        <Text style={{ fontSize: 12.5, fontWeight: "570", color: token("red") }}>结束</Text>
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
      {phase() === "muted" || phase() === "ended" ? (
        <Icon name="mic-off" size={16} color={color()} />
      ) : (
        <Wave color={color()} height={22} count={5} />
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
        {current().voiceFolded && phase() !== "ended" ? <VoicePill /> : null}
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

function SectionHead(props: {
  title: string;
  count?: number | (() => number);
  note?: string;
}) {
  return (
    <View
      style={{
        minHeight: 34,
        paddingTop: 9,
        paddingBottom: 6,
        paddingHorizontal: 3,
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
      }}
    >
      <View style={{ flexDirection: "row", alignItems: "center", gap: 6 }}>
        <Text style={{ fontSize: 14.5, fontWeight: "655", color: token("ink") }}>{props.title}</Text>
        {props.count === undefined ? null : (
          <Text style={{ fontSize: 12, fontWeight: "580", color: token("lite") }}>
            {typeof props.count === "function" ? props.count() : props.count}
          </Text>
        )}
      </View>
      {props.note ? (
        <Text style={{ fontSize: 12, color: token("text2") }}>{props.note}</Text>
      ) : null}
    </View>
  );
}

function PendingRow(props: {
  title: string;
  detail: string;
  time: string;
  last?: boolean;
}) {
  return (
    <>
      <View
        testID="pending-row"
        style={{
          minHeight: 57,
          paddingHorizontal: 13,
          flexDirection: "row",
          alignItems: "center",
          gap: 9,
        }}
      >
        <View style={{ width: 16, alignItems: "center", justifyContent: "center" }}>
          <View
            style={{
              width: 8,
              height: 8,
              borderRadius: 4,
              backgroundColor: "#f16a50",
            }}
          />
        </View>
        <View style={{ flex: 1, minWidth: 0 }}>
          <Text
            style={{
              fontSize: 15,
              fontWeight: "575",
              letterSpacing: -0.15,
              color: token("ink"),
              numberOfLines: 1,
            }}
          >
            {props.title}
          </Text>
          <Text
            style={{
              marginTop: 3,
              fontSize: 12.5,
              color: token("text2"),
              numberOfLines: 1,
            }}
          >
            {props.detail}
          </Text>
        </View>
        <Text
          style={{
            alignSelf: "flex-start",
            marginTop: 11,
            fontSize: 11.8,
            color: token("lite"),
            fontVariant: ["tabular-nums"],
            numberOfLines: 1,
          }}
        >
          {props.time}
        </Text>
        <Icon name="chevron" size={15} color={token("lite")} />
      </View>
      {!props.last ? (
        <View style={{ height: 1, marginLeft: 37, backgroundColor: token("line") }} />
      ) : null}
    </>
  );
}

function TaskRow(props: {
  id: string;
  title: string;
  detail: string;
  time: string;
  progress?: number;
  last?: boolean;
}) {
  const current = () => state();
  const paused = () => current().paused.includes(props.id);
  return (
    <>
      <View style={{ height: 57, flexDirection: "row", alignItems: "center" }}>
        <PressButton
          testID={`task-${props.id}`}
          label={`打开任务 ${props.title}`}
          onPress={() => dispatch(`task.open:${props.id}`)}
          style={{
            flex: 1,
            minWidth: 0,
            height: 57,
            paddingLeft: 13,
            flexDirection: "row",
            alignItems: "center",
            gap: 9,
          }}
        >
          <View style={{ width: 16, alignItems: "center", justifyContent: "center" }}>
            {paused() ? (
              <Icon name="play" size={15} color={token("amber")} />
            ) : (
              <Icon name="spinner" size={15} color={token("amber")} />
            )}
          </View>
          <View style={{ flex: 1, minWidth: 0 }}>
            <Text
              style={{
                fontSize: 15,
                fontWeight: "575",
                letterSpacing: -0.15,
                color: token("ink"),
                numberOfLines: 1,
              }}
            >
              {props.title}
            </Text>
            <Text
              style={{
                marginTop: 3,
                fontSize: 12.5,
                color: token("text2"),
                numberOfLines: 1,
              }}
            >
              {paused() ? "已暂停 · " : ""}
              {props.detail}
            </Text>
          </View>
          <View style={{ alignItems: "flex-end" }}>
            <Text
              style={{
                fontSize: 11,
                color: token("lite"),
                fontVariant: ["tabular-nums"],
                numberOfLines: 1,
              }}
            >
              {props.time}
            </Text>
            {props.progress === undefined ? null : (
              <View
                style={{
                  width: 37,
                  height: 3,
                  marginTop: 7,
                  borderRadius: 9,
                  backgroundColor: token("chip"),
                  overflow: "hidden",
                }}
              >
                <View
                  style={{
                    width: `${props.progress}%`,
                    height: 3,
                    borderRadius: 10,
                    backgroundColor: token("brand"),
                  }}
                />
              </View>
            )}
          </View>
        </PressButton>
        <PressButton
          testID={`pause-${props.id}`}
          label={paused() ? `继续${props.title}` : `暂停${props.title}`}
          onPress={() => dispatch(`task.toggle:${props.id}`)}
          style={{
            width: 42,
            height: 51,
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <Icon name={paused() ? "play" : "pause"} size={15} color={token("text2")} />
        </PressButton>
      </View>
      {!props.last ? (
        <View style={{ height: 1, marginLeft: 37, backgroundColor: token("line") }} />
      ) : null}
    </>
  );
}

function DeviceRow(props: {
  name: string;
  detail: string;
  online: boolean;
  last?: boolean;
}) {
  return (
    <>
      <View
        style={{
          minHeight: 43,
          paddingHorizontal: 13,
          flexDirection: "row",
          alignItems: "center",
          gap: 9,
        }}
      >
        <View style={{ width: 14, alignItems: "center", justifyContent: "center" }}>
          <View
            style={{
              width: 8,
              height: 8,
              borderRadius: 4,
              backgroundColor: props.online ? "#39bf84" : token("lite"),
            }}
          />
        </View>
        <Text
          style={{
            flex: 1,
            fontSize: 14,
            fontWeight: "530",
            color: token("ink"),
            numberOfLines: 1,
          }}
        >
          {props.name}
        </Text>
        <Text
          style={{
            fontSize: 12,
            color: props.online ? token("text2") : token("text2"),
            numberOfLines: 1,
          }}
        >
          {props.detail}
        </Text>
        <Icon name="chevron" size={15} color={token("lite")} />
      </View>
      {!props.last ? (
        <View style={{ height: 1, marginLeft: 37, backgroundColor: token("line") }} />
      ) : null}
    </>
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
        style={{
          width: 37,
          height: 39,
          borderRadius: 11,
          backgroundColor: token("tint"),
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Icon name="auto" size={21} color={token("orange")} />
      </View>
      <View style={{ flex: 1, minWidth: 0 }}>
        <Text style={{ fontSize: 14.5, fontWeight: "575", color: token("ink") }}>自动化</Text>
        <Text style={{ marginTop: 1, fontSize: 12, color: token("text2"), numberOfLines: 1 }}>
          2 条启用 · 21:00 整理桌面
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
      {!current().voiceFolded ? <VoiceBar /> : null}
      <Scroll
        testID="home-scroll"
        scrollbar={false}
        style={{ flex: 1 }}
        contentStyle={{ paddingHorizontal: 16, paddingBottom: 6 }}
      >
        <View testID="home-content">
          <SectionHead title="等你确认" count={() => current().pendingCount} />
          <View
            testID="pending-card"
            style={{
              borderRadius: token("radius-card"),
              backgroundColor: token("cardP"),
              overflow: "hidden",
            }}
          >
            <PendingRow
              title="周五日程冲突"
              detail="两场会议重叠 · 日历"
              time="2 分钟"
            />
            <PendingRow
              title="报销单导出"
              detail="选择保存位置 · 6 张票据"
              time="8 分钟"
              last
            />
          </View>

          <SectionHead title="正在做" count={() => current().activeCount} />
          <View
            testID="active-card"
            style={{
              borderRadius: token("radius-card"),
              backgroundColor: token("cardP"),
              overflow: "hidden",
            }}
          >
            <TaskRow
              id="interview-transcript"
              title="访谈录音转写"
              detail="Mac · 已转写 18 / 32 分钟"
              time="刚刚"
              progress={56}
            />
            <TaskRow
              id="download-classify"
              title="下载文件分类"
              detail="Mac · 已分类 36 / 52 个"
              time="1 分钟"
              progress={69}
            />
            <TaskRow
              id="offline-map"
              title="离线地图下载"
              detail="手机 · 68 / 120 MB"
              time="3 分钟"
              progress={57}
              last
            />
          </View>

          <SectionHead
            title="设备"
            note={`${current().onlineCount} / ${current().deviceTotal} 在线`}
          />
          <View
            testID="device-card"
            style={{
              borderRadius: token("radius-card"),
              backgroundColor: token("cardP"),
              overflow: "hidden",
            }}
          >
            <DeviceRow name="MacBook Pro" detail="局域网直连 · 2 项运行" online />
            <DeviceRow name="Redmi K30" detail="本机 · 1 项运行" online />
            <DeviceRow name="Mac mini" detail="离线 · 昨天 22:14" online={false} last />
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
const MAP_ROUTE = new Path2D(
  "M92 412 161 386 151 350 214 324 198 283 262 253 246 209",
);
const MAP_PIN = new Path2D(
  "M246 214q-15-17-15-26a15 15 0 0 1 30 0q0 9-15 26",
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

        cx.fillStyle = "#49665b";
        cx.font = "13px sans-serif";
        cx.textAlign = "center";
        cx.fillText("艺术街区", 287, 155);
        cx.fillText("大学路", 142, 205);
        cx.fillText("演武公园", 76, 286);
        cx.fillText("厦门大学", 310, 347);
        cx.fillStyle = "#47778b";
        cx.font = "18px sans-serif";
        cx.fillText("厦门湾", 264, 533);

        cx.strokeStyle = "#ffffff";
        cx.lineWidth = 13;
        cx.lineCap = "round";
        cx.lineJoin = "round";
        cx.stroke(MAP_ROUTE);
        cx.strokeStyle = "#1279ed";
        cx.lineWidth = 7;
        cx.stroke(MAP_ROUTE);

        cx.fillStyle = "#2379ee";
        cx.globalAlpha = 0.21;
        cx.beginPath();
        cx.arc(92, 412, 20, 0, Math.PI * 2);
        cx.fill();
        cx.globalAlpha = 1;
        cx.fillStyle = "#1675ed";
        cx.beginPath();
        cx.arc(92, 412, 9, 0, Math.PI * 2);
        cx.fill();
        cx.strokeStyle = "#ffffff";
        cx.lineWidth = 3;
        cx.stroke();

        cx.fillStyle = "#eb5943";
        cx.fill(MAP_PIN);
        cx.fillStyle = "#ffffff";
        cx.beginPath();
        cx.arc(246, 188, 5, 0, Math.PI * 2);
        cx.fill();
        cx.restore();
      }}
    />
  );
}

function FloatingPaw() {
  const current = () => state();
  const phase = () => current().voicePhase as VoicePhase;
  const expanded = () => current().pawExpanded;
  const off = () => phase() === "muted" || phase() === "ended";
  return (
    <View
      testID="floating-paw"
      style={{
        position: "absolute",
        top: 112,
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
          style={{ width: 19, height: 19 }}
          draw={(cx) => drawPaw(cx, 19, "#ffbe84")}
        />
        {off() ? (
          <Icon name="mic-off" size={18} color="#fff4e1" />
        ) : (
          <Wave color={phase() === "answering" ? "#79d6a8" : "#ffae6c"} height={22} count={5} />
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
                paddingLeft: 7,
                paddingRight: 7,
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
              paddingLeft: 7,
              paddingRight: 7,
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
              paddingLeft: 7,
              paddingRight: 7,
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
  const started = () => current().routeStarted;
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
        <Text style={{ flex: 1, fontSize: 15, color: "#26342e" }}>沙坡尾</Text>
        <View
          style={{
            width: 31,
            height: 31,
            borderRadius: 16,
            backgroundColor: "#c4e4da",
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <Text style={{ fontSize: 14, color: "#225046" }}>周</Text>
        </View>
      </View>
      <View
        testID="map-tip"
        style={{
          position: "absolute",
          bottom: 220,
          left: 16,
          paddingHorizontal: 14,
          paddingVertical: 10,
          borderRadius: 14,
          backgroundColor: "#ffffff",
          boxShadow: "0 3px 9px rgba(39, 53, 36, 0.13)",
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
        }}
      >
        <Icon name="route" size={17} color="#26342e" />
        <Text style={{ fontSize: 13, fontWeight: "550", color: "#26342e" }}>步行路线示意</Text>
      </View>
      {current().pawVisible && phase() !== "ended" ? <FloatingPaw /> : null}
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
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            marginBottom: 9,
          }}
        >
          <Text style={{ fontSize: 18, fontWeight: "650", color: "#26342e" }}>
            我的位置 → 沙坡尾
          </Text>
          <Text style={{ fontSize: 22, fontWeight: "650", color: "#087f62" }}>14 分钟</Text>
        </View>
        <View
          style={{
            paddingBottom: 16,
            borderBottomWidth: 1,
            borderBottomColor: "#e7edea",
          }}
        >
          <Text style={{ fontSize: 13, color: "#58635f" }}>步行 · 960 米 · 沿大学路</Text>
        </View>
        <PressButton
          testID="route-start"
          label={started() ? "结束导航" : "开始导航"}
          onPress={() => dispatch(started() ? "route.stop" : "route.start")}
          style={{
            marginTop: 14,
            height: 46,
            borderRadius: 22,
            backgroundColor: "#147a64",
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "center",
            gap: 6,
          }}
        >
          <Icon name="up" size={18} color="#ffffff" />
          <Text style={{ fontSize: 13.5, fontWeight: "570", color: "#ffffff" }}>
            {started() ? "结束导航" : "开始导航"}
          </Text>
        </PressButton>
      </View>
    </View>
  );
}

function Placeholder(props: { title: string; detail: string }) {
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
      </View>
    </View>
  );
}

function SecondaryPage(props: { tab: Tab }) {
  if (props.tab === "tasks") {
    return <Placeholder title="任务" detail="任务的完整记录会在共享任务页中继续。" />;
  }
  if (props.tab === "conversation") {
    return <Placeholder title="对话" detail="语音对话和文字补充会在这里继续。" />;
  }
  if (props.tab === "devices") {
    return <Placeholder title="设备" detail="已配对 3 台设备，2 台在线。" />;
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
            <Icon name={tab.icon} size={21} color={color()} />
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

function App() {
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
    </View>
  );
}

mount(App);
