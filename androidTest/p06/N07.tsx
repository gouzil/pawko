import { mount, nativeComponent, signal, Text, View } from "nsh";

const Control = nativeComponent<{ action: string }, { state: string }>(
  "test.p06", {props: ["action"], events: ["state"]});
const Guest = nativeComponent<Record<string, never>>("test.n07.guest", {props: []});
const state = signal("合成会话 · 未启动");
const action = signal("");
const shown = signal(false);
let turn = 0;
const send = (command: string) => () => action.set(++turn + "|" + command);
const button = (label: string, command: () => void) => (
  <View style={{flex: 1, height: 39, alignItems: "center", justifyContent: "center"}} onPress={command}>
    <Text>{label}</Text>
  </View>
);
mount(() => (
  <View style={{flex: 1, paddingTop: 42, paddingHorizontal: 16}}>
    <Text style={{fontSize: 21}}>限额与独立控制 · 隔离实窗</Text>
    <View style={{height: 65}}><Text>{() => state()}</Text></View>
    <View style={{flexDirection: "row"}}>
      {button("新建合成会话", send("new"))}
      {button("启动独立清单", send("n07-prepare"))}
      {button("继续清单", send("n07-progress"))}
    </View>
    <View style={{flexDirection: "row"}}>
      {button("打断播报", send("interrupt"))}
      {button("静音", send("mute"))}
      {button("停止语音", send("stop"))}
    </View>
    <View style={{flexDirection: "row"}}>
      {button("打开受控页", () => shown.set(true))}
      {button("退出受控页", () => shown.set(false))}
      {button("查看会话", send("show"))}
    </View>
    {() => shown() ? <Guest style={{height: 140}}/> : null}
    <Control action={action()} onState={raw => state.set(raw)} style={{height: 1}}/>
  </View>
));
