// Handwritten diagnostic of the official slider, not an app or generated page.
import { mount, signal, Text, View } from "nsh";
import { Slider } from "nsh/base";
const weight=signal(10), events=signal("");
function App() { return <View style={{padding:20,width:340}}>
  <Text>{`events:${events()}`}</Text><Text>{`value:${weight()}`}</Text>
  <Slider accessibilityLabel="control weight" value={weight()} min={1} max={10} step={1} onChange={({value})=>{if(typeof value === "number"){events.set(events()+value+",");weight.set(value)}}} trackClass="h-8 justify-center px-[10px]" indicatorClass="h-2 rounded-full" thumbStyle={{width:20,height:20,backgroundColor:"#777777"}} style={{width:280,height:32}} />
</View>; }
mount(App);
