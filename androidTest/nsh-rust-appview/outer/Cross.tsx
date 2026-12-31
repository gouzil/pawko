import { mount, nativeComponent, signal, Text, View } from "nsh";

// Test controls only schedule host lifecycle actions outside the signed page.
const Old = nativeComponent<{ phase: number }, {}>("test.mini-app", { props: ["phase"], events: [] });
const Next = nativeComponent<{}, {}>("test.next-app", { props: [], events: [] });
const phase = signal(0);
const oldMounted = signal(true);
const steps = ["COMMIT", "RELEASE", "CLOSE", "MOUNT", "DONE"];
mount(() => (
  <View style={{ flex: 1, paddingTop: 32 }}>
    <View style={{ height: 48, justifyContent: "center", alignItems: "center" }}
          onPress={() => { if (phase() === 2) oldMounted.set(false);
            if (phase() < 4) phase.set(phase() + 1); }}>
      <Text>{() => steps[phase()]}</Text>
    </View>
    {oldMounted() && <Old phase={phase()} style={{ height: 550 }} />}
    {phase() === 4 && <Next style={{ height: 550 }} />}
  </View>
));
