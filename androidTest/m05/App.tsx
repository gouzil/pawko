import { mount, nativeComponent, signal, Text, View } from "nsh";

const Control = nativeComponent<{ action: string }, { state: string }>(
  "test.m05", {props: ["action"], events: ["state"]});
const state = signal("地图待下载");
const action = signal("");
let turn = 0;
const button = (label: string, command: string) => (
  <View style={{height: 43, alignItems:"center", justifyContent:"center"}}
        onPress={() => action.set(++turn + "|" + command)}>
    <Text>{label}</Text>
  </View>
);
mount(() => (
  <View style={{flex: 1, paddingTop: 80, paddingHorizontal: 20}}>
    <Text style={{fontSize: 24}}>离线地图 · 合成图块</Text>
    <Text>{() => state()}</Text>
    {button("下载本地样例", "start")}
    {button("回读下载进度", "inspect")}
    <Control action={action()} onState={raw => state.set(raw)} style={{height:1}}/>
  </View>
));
