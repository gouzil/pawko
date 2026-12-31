import { mount, nativeComponent, signal, Text, View } from "nsh";

const Page = nativeComponent<{ action: string }, { caption: string }>(
  "test.mini-app", { props: ["action"], events: ["caption"] });
const action = signal("");
const caption = signal("对话首发 · 恢复测试");
const mode: string = "__RECOVERY_MODE__";
const upgrade = mode.startsWith("upgrade-");
const rows = upgrade ? [
  [["初始化测试信任", "init"], ["领取对话构建", "claim"], ["批准首版", "approve"]],
  [["确认并启用首版", "confirm"], ["核验旧版冷开", "probe-old"]],
  ...(mode === "upgrade-approval" ? [
    [["模拟丢升级批准回执", "revise-interrupt"], ["核对升级批准", "inspect-upgrade-approval"]],
    [["确认升级批准", "confirm-upgrade"], ["启用已确认新版", "enable-upgrade"]],
  ] : [
    [["批准改版", "revise"], ["模拟丢升级启用回执", "enable-interrupt"]],
    [["模拟升级回执不可查", "inspect-upgrade-unknown"], ["核对升级启用", "inspect-upgrade-activation"],
      ["恢复原新版", "recover-upgrade"]],
  ]),
] : [
  [["初始化测试信任", "init"], ["领取对话构建", "claim"], ["批准首版", "approve"]],
  [["核对批准回执", "inspect-approval"], ["确认并启用首版", "confirm"], ["启用并模拟丢回执", "confirm-interrupt"]],
  [["模拟回执暂不可查", "inspect-unknown"], ["核对原启用回执", "inspect-activation"], ["恢复原首版", "recover-activation"]],
];

mount(() => (
  <View style={{ flex: 1, paddingTop: 22 }}>
    <Text>{() => caption()}</Text>
    {rows.map(row => (
      <View style={{ flexDirection: "row", justifyContent: "space-evenly" }}>
        {row.map(([label, value]) => (
          <View style={{ height: upgrade ? 28 : 34, justifyContent: "center", paddingHorizontal: 4 }}
                onPress={() => action.set(value)}><Text>{label}</Text></View>
        ))}
      </View>
    ))}
    <Page action={action()} onCaption={value => caption.set(value)} style={{ height: upgrade ? 540 : 550 }} />
  </View>
));
