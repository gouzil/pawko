import { Text, View, signal } from "nsh";
import { PressButton, dispatch } from "./Shell";

function TestButton(props: {
  label: string;
  text: string;
  testID: string;
  onPress: () => void;
}) {
  return (
    <PressButton
      testID={props.testID}
      label={props.label}
      onPress={props.onPress}
      style={{
        height: 34,
        paddingHorizontal: 10,
        borderRadius: 10,
        backgroundColor: "#34343a",
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      <Text style={{ fontSize: 12, fontWeight: "600", color: "#ffffff" }}>
        {props.text}
      </Text>
    </PressButton>
  );
}

export function TestControls() {
  const open = signal(true);
  return (
    <View
      style={{
        position: "absolute",
        left: 8,
        right: 8,
        bottom: 86,
      }}
    >
      {open() ? (
        <View
          testID="test-controls"
          style={{
            padding: 8,
            borderRadius: 14,
            backgroundColor: "#202126",
            flexDirection: "row",
            alignItems: "center",
            gap: 6,
          }}
        >
          <Text style={{ fontSize: 12, fontWeight: "650", color: "#fff4e1" }}>测试入口</Text>
          <TestButton
            testID="test-idle"
            label="测试：回到空闲"
            text="空闲"
            onPress={() => dispatch("test.idle")}
          />
          <TestButton
            testID="test-listen"
            label="测试：进入监听"
            text="监听"
            onPress={() => dispatch("test.listen")}
          />
          <TestButton
            testID="test-answer"
            label="测试：进入回答"
            text="回答"
            onPress={() => dispatch("test.answer")}
          />
          <TestButton
            testID="test-hide"
            label="关闭测试入口"
            text="关闭"
            onPress={() => open.set(false)}
          />
        </View>
      ) : null}
    </View>
  );
}
