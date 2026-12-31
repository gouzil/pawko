import { mount, nativeComponent, View } from "nsh";
const Mini = nativeComponent<{}, {}>("test.mini-app", { props: [], events: [] });
mount(() => <View style={{ flex: 1, paddingTop: 80 }}><Mini style={{ height: 550 }} /></View>);
