import { host, mount, Text, View } from "nsh";

const post = (event: string) => host.post("pawko.fixture.n07", {event, epoch_ms: Date.now()});

// Use the same pulse and alive observations as the fixed personal fixture.
// A finite fallback ends the synthetic loop even if JS budgeting is absent.
function exercise(long: boolean) {
  const start = Date.now();
  const duration = long ? 4500 : 1000;
  let pulse = start;
  post(long ? "limit_begin" : "normal_begin");
  while (Date.now() - start < duration) {
    const now = Date.now();
    if (now >= pulse) {
      post("pulse");
      pulse = now + 70;
    }
  }
  post(long ? "limit_returned" : "normal_returned");
}

const button = (label: string, command: () => void) => (
  <View style={{height: 38, alignItems: "center", justifyContent: "center"}} onPress={command}>
    <Text>{label}</Text>
  </View>
);
mount(() => (
  <View>
    {button("正常有限任务", () => exercise(false))}
    {button("触发运行限额", () => exercise(true))}
    {button("检查受控页", () => post("alive"))}
  </View>
));
