import { expect, open, test } from "nsh/test";
test("travel drag, saved input and revised reopen", async () => {
  const names = ["Alice", "Bob", "Child"];
  const first = await open("./verified-1.js", {width:400,height:700});
  await first.waitFor("Ready");
  for (const name of names) expect(first.texts()).toContain(`${name} 100.00`);
  for (const name of names) {
    const graph = `label:${name} graph`, before = first.layout(graph)!.width;
    await first.drag(`label:${name} weight`, {x:name === "Child" ? -80 : -150,y:0});
    await first.waitUntil(() => first.layout(graph)!.width !== before);
    const amounts = first.texts().filter(t => names.some(n => t.startsWith(n+" "))).map(t=>Math.round(Number(t.split(" ").at(-1))*100));
    expect(amounts.length).toBe(3); expect(amounts.reduce((a,b)=>a+b,0)).toBe(30000);
    console.log(name, JSON.stringify(amounts), first.layout(graph)!.width);
  }
  await first.waitUntil(() => JSON.parse(first.storage()["synthetic-plan-inputs-v1"] || "{}").weights?.join(",") === "5,5,7");
  const saved = first.storage();
  const revised = await open("./verified-2.js", {width:400,height:700,storage:saved});
  await revised.waitFor("Ready");
  expect(revised.storage()["synthetic-plan-inputs-v1"]).toBe(saved["synthetic-plan-inputs-v1"]);
  expect(revised.texts().filter(t=>names.some(n=>t.startsWith(n+" ")))).toEqual(first.texts().filter(t=>names.some(n=>t.startsWith(n+" "))));
  const fresh = await open("./verified-2.js", {width:400,height:700});
  await fresh.waitFor("Ready");
  expect(fresh.texts()).toContain("Alice 120.00"); expect(fresh.texts()).toContain("Bob 120.00"); expect(fresh.texts()).toContain("Child 60.00");
});
