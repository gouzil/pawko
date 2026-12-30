import { host, nativeComponent, signal, Text, View } from "nsh";
import { readFile } from "fs/promises";

// Reuse the SDK Headless native-event fixture's toggle shape. It has no native backend.
const Toggle = nativeComponent<{ checked: boolean }, { change: { checked: boolean } }>(
  "acme.toggle", { props: ["checked"], events: ["change"] }
);
const result = signal("N04 模拟组件未触发");
let events = 0;

async function describe(call: () => Promise<unknown>): Promise<string> {
  try {
    await call();
    return "resolved";
  } catch (error: any) {
    return error.code ?? error.name;
  }
}

export function ManualBoundaryProbe() {
  return <View>
    <Toggle testID="n04-native" checked={false} style={{ width: 48, height: 24 }}
      onChange={async () => {
        events += 1;
        // No real transport or ledger provider is installed in this fixture.
        const [network, file, ledger] = await Promise.all([
          describe(() => fetch("https://example.invalid/n04")),
          describe(() => readFile("/synthetic/ledger/n04.txt")),
          describe(() => host.call("pawko.ledger.read", { fixture: "n04" })),
        ]);
        result.set(`N04 event=${events} network=${network} file=${file} host=${ledger}`);
      }} />
    <Text>{result()}</Text>
  </View>;
}
