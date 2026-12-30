import { mount, nativeComponent, signal, Text, View } from "nsh";

const Control = nativeComponent<{ action: string }, { state: string }>(
  "test.p06", {props: ["action"], events: ["state"]});
const state = signal("合成会话 · 未启动");
const action = signal("");
let turn = 0;
const button = (label: string, command: string) => (
  <View style={{height: 43, alignItems:"center", justifyContent:"center"}}
        onPress={() => action.set(++turn + "|" + command)}>
    <Text>{label}</Text>
  </View>
);
mount(() => (
  <View style={{flex: 1, paddingTop: 42, paddingHorizontal: 18}}>
    <Text style={{fontSize: 21}}>内置交互 · 合成设备</Text>
    <Text>{() => state()}</Text>
    {button("新建合成会话", "new")}
    {button("申请切换到引导版", "switch")}
    {button("模拟播报停止回执", "playback")}
    {button("模拟收音停止回执", "capture")}
    {button("查看会话", "show")}
    {button("继续本次会话", "resume")}
    {button("确认相册导出", "approve")}
    {button("只暂停相册", "pause")}
    {button("模拟执行端确认暂停", "ack")}
    {button("继续相册并复核封面", "album-resume")}
    {button("执行相册导出", "export")}
    {button("模拟重新授权相册", "authorize")}
    <Text>关闭本页后，长按启动器中的 Pawko06 图标</Text>
    <Text>系统快捷方式可打断、静音、急停或撤权</Text>
    <Control action={action()} onState={raw => state.set(raw)} style={{height:1}}/>
  </View>
));
