import { expect, open, test } from "nsh/test";

type Input = {total:number,ids:string[],weights:number[]};
// Test VM stand-in only: this is not the Rust service or platform authorization.
test("signed extracted page emits host calls on real drags", async () => {
  let saved: Input | null = null, denied = false, updates = 0;
  const clone = (v:Input):Input => JSON.parse(JSON.stringify(v));
  function result(v:Input) {
    const sum = v.weights.reduce((a,b)=>a+b,0);
    const exact = v.weights.map(w=>v.total*w/sum);
    const amounts = exact.map(Math.floor);
    const order = exact.map((x,i)=>({i,f:x-Math.floor(x)})).sort((a,b)=>b.f-a.f || a.i-b.i);
    const remainder=v.total-amounts.reduce((a,b)=>a+b,0);
    for (let k=0;k<remainder;k++) amounts[order[k].i]++;
    return {inputs:clone(v),amounts};
  }
  const handlers = {
    "pawko.split.open": (request:Input) => result(saved || request),
    "pawko.split.update": (request:Input) => {
      if (denied) throw new Error("synthetic revoke");
      if (JSON.stringify(request.ids)!=='["alice","bob","child"]') throw new Error("bad ids");
      saved=clone(request); updates++; return result(saved);
    }
  };
  const names=["Alice","Bob","Child"];
  const app=await open("./verified-1.js",{width:400,height:700,host:{handlers}});
  await app.waitFor("Ready");
  for (const name of names) {
    const graph=`label:${name} graph`,before=app.layout(graph)!.width, count=updates;
    await app.drag(`label:${name} weight`,{x:name==='Child'?-80:-150,y:0});
    await app.waitUntil(()=> {
      const current=app.texts().filter(t=>names.some(n=>t.startsWith(n+" "))).map(t=>Math.round(Number(t.split(" ").at(-1))*100));
      return updates>count && app.layout(graph)!.width!==before && current.length===3 && current.reduce((a,b)=>a+b,0)===30000;
    });
    const shares=app.texts().filter(t=>names.some(n=>t.startsWith(n+" "))).map(t=>Math.round(Number(t.split(" ").at(-1))*100));
    expect(shares.length).toBe(3);expect(shares.reduce((a,b)=>a+b,0)).toBe(30000);
    expect(Math.abs(app.layout(graph)!.width-shares[names.indexOf(name)]*280/30000)<1).toBe(true);
    console.log("DRAG",name,JSON.stringify(shares),app.layout(graph)!.width);
  }
  const extra=updates;
  await app.drag("label:Alice weight",{x:-150,y:0});
  await app.waitUntil(()=>updates>extra && saved!==null && saved.weights[0]!==saved.weights[1]);
  const before=JSON.stringify(saved), oldUpdates=updates;
  console.log("INPUTS",before);
  const revised=await open("./verified-2.js",{width:400,height:700,host:{handlers}});
  await revised.waitFor("Ready");
  expect(JSON.stringify(saved)).toBe(before);
  expect(revised.texts().filter(t=>names.some(n=>t.startsWith(n+" ")))).toEqual(app.texts().filter(t=>names.some(n=>t.startsWith(n+" "))));
  denied=true;
  await revised.drag("label:Alice weight",{x:100,y:0});
  await revised.waitFor("Update denied");
  expect(updates).toBe(oldUpdates);expect(JSON.stringify(saved)).toBe(before);
  console.log("SIMULATED_REOPEN",before,"REVOKE_WRITES",updates-oldUpdates);
});
