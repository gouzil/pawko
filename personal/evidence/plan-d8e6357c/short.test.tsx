import { expect, open, test } from "nsh/test";
test("four model-planned controls update shares and graphs", async () => {
  const app = await open("./verified.js", {width:400,height:800});
  await app.waitFor("Ready");
  const names = ["Ada", "Bo", "Cy", "Dee"];
  for (const n of names) expect(app.texts()).toContain(`${n} 60.00`);
  for (const n of names) {
    const label = `label:${n} weight`, graph = `label:${n} graph`;
    const before = app.layout(graph)!.width;
    await app.drag(label, {x:-150,y:0});
    await app.waitUntil(() => app.layout(graph)!.width !== before);
    const amounts = app.texts().filter(t => names.some(n => t.startsWith(n + " "))).map(t => Math.round(Number(t.split(" ").at(-1))*100));
    expect(amounts.length).toBe(4);
    expect(amounts.reduce((a,b)=>a+b,0)).toBe(24000);
    console.log(n, JSON.stringify(amounts), app.layout(graph)!.width);
  }
});
