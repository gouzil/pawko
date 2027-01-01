import { mount } from "nsh";
import { ShellView } from "./Shell";
import { TestControls } from "./TestControls";

function TestApp() {
  return <ShellView overlay={<TestControls />} />;
}

mount(TestApp);
