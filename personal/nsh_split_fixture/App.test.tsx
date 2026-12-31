import { expect, open, test } from "nsh/test";
import { split } from "./split";

test("integer split agrees with Rust vectors", () => {
  expect(split(30000,[2,2,1])).toEqual([12000,12000,6000]);
  expect(split(100,[1,1,1])).toEqual([34,33,33]);
});

test("three independent drags preserve total and stored inputs across revision", async () => {
  const app = await open("./App.tsx", {width:400,height:700});
  await app.waitFor("Total 300.00");
  expect(app.count("label:Adult A weight")).toBe(1);
  expect(app.count("label:Adult B weight")).toBe(1);
  expect(app.count("label:Child weight")).toBe(1);
  for (const label of ["Adult A weight", "Adult B weight", "Child weight"]) {
    const graph = `label:${label.replace("weight", "graph")}`;
    const previousWidth = app.layout(graph)!.width;
    const before = app.texts().filter(t => /^(Adult A|Adult B|Child) /.test(t));
    await app.drag(`label:${label}`, {x:180,y:0});
    await app.waitUntil(() => JSON.stringify(app.texts().filter(t => /^(Adult A|Adult B|Child) /.test(t))) !== JSON.stringify(before));
    const amounts = app.texts().filter(t => /^(Adult A|Adult B|Child) /.test(t)).map(t => Math.round(Number(t.split(" ").at(-1)) * 100));
    expect(amounts.reduce((x,y) => x+y,0)).toBe(30000);
    const index = label.startsWith("Adult A") ? 0 : label.startsWith("Adult B") ? 1 : 2;
    await app.waitUntil(() => Math.abs(app.layout(graph)!.width - amounts[index] * 280 / 30000) < 1);
    expect(app.layout(graph)!.width === previousWidth).toBe(false);
    console.log(label, JSON.stringify(amounts), app.layout(graph)!.width);
  }
  await app.press("label:Add ten");
  await app.waitFor("Total 310.00");
  await app.waitUntil(() => JSON.parse(app.storage()["pawko-synthetic-split-v1"] || "{}").total === 31000);
  const saved = app.storage();
  const revised = await open("./Revised.tsx", {width:400,height:700,storage:saved});
  await revised.waitFor("Total 310.00");
  expect(revised.texts().filter(t => /^(Adult A|Adult B|Child) /.test(t))).toEqual(app.texts().filter(t => /^(Adult A|Adult B|Child) /.test(t)));
  expect(revised.storage()["pawko-synthetic-split-v1"]).toBe(saved["pawko-synthetic-split-v1"]);
});

test("fresh revision starts with half child share", async () => {
  const app = await open("./Revised.tsx", {width:400,height:700});
  await app.waitFor("Total 300.00");
  expect(app.texts()).toContain("Adult A 120.00");
  expect(app.texts()).toContain("Adult B 120.00");
  expect(app.texts()).toContain("Child 60.00");
});
