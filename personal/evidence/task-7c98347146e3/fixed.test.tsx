import { expect, open, test } from "nsh/test";
type Input={total:number,ids:string[],weights:number[]};
function receipt(input:Input) {const n=input.weights.reduce((a,b)=>a+b,0),raw=input.weights.map(x=>x*input.total/n),amounts=raw.map(Math.floor);const rem=input.total-amounts.reduce((a,b)=>a+b,0);const ix=raw.map((x,i)=>({i,v:x-Math.floor(x)})).sort((a,b)=>b.v-a.v||a.i-b.i);for(let i=0;i<rem;i++)amounts[ix[i].i]++;return {inputs:input,amounts};}
const delay=()=>new Promise<void>(r=>setTimeout(r,30));
for(const [name,steps,expected] of [["short",[-30],9],["long",[-150],5],["reverse",[-150,150],10],["continuous",[-150,-150],1]] as [string,number[],number][]) {
  test(name+" retains final real slider value with delayed host",async()=>{
    const ctl=await open("./control.tsx",{width:400,height:700});
    const requests:number[]=[];let inFlight=0,maxFlight=0;
    const app=await open("./verified-1.js",{width:400,height:700,host:{handlers:{
      "pawko.split.open":(v:Input)=>receipt(v),
      "pawko.split.update":async(v:Input)=>{requests.push(v.weights[0]);inFlight++;maxFlight=Math.max(maxFlight,inFlight);await delay();inFlight--;return receipt(v);}
    }}});
    await app.waitFor("Ready");
    for(const x of steps){await ctl.drag("label:control weight",{x,y:0});await app.drag("label:Alice weight",{x,y:0});}
    await app.waitUntil(()=>requests.at(-1)===expected && inFlight===0);
    const expectedText=`Alice ${(receipt({total:30000,ids:["alice","bob","child"],weights:[expected,10,10]}).amounts[0]/100).toFixed(2)}`;
    await app.waitFor(expectedText);
    expect(ctl.texts()).toContain(`value:${expected}`);expect(maxFlight).toBe(1);
    console.log("FIXED",name,"CONTROL",JSON.stringify(ctl.texts()),"REQUESTS",JSON.stringify(requests),"DISPLAY",expectedText,"MAX_IN_FLIGHT",maxFlight);
  });
}
test("denied in-flight edit stops later writes and restores confirmed receipt",async()=>{
  let attempts=0;
  const app=await open("./verified-1.js",{width:400,height:700,host:{handlers:{
    "pawko.split.open":(v:Input)=>receipt(v),
    "pawko.split.update":async(_v:Input)=>{attempts++;await delay();throw new Error("synthetic denied");}
  }}});
  await app.waitFor("Ready");await app.drag("label:Alice weight",{x:-150,y:0});await app.waitFor("Update denied");
  expect(attempts).toBe(1);expect(app.texts()).toContain("Alice 100.00");
  await app.drag("label:Alice weight",{x:-150,y:0});expect(attempts).toBe(1);
  console.log("FIXED_DENIED",attempts,JSON.stringify(app.texts()));
});
test("three independent real slider drags survive simulated revision",async()=>{
  let saved:Input|null=null;
  const handlers={
    "pawko.split.open":(v:Input)=>receipt(saved||v),
    "pawko.split.update":async(v:Input)=>{await delay();saved=JSON.parse(JSON.stringify(v));return receipt(v);}
  };
  const app=await open("./verified-1.js",{width:400,height:700,host:{handlers}});await app.waitFor("Ready");
  const names=["Alice","Bob","Child"], targets=[5,5,7];
  for(let i=0;i<3;i++){
    const prior=app.layout(`label:${names[i]} graph`)!.width;
    await app.drag(`label:${names[i]} weight`,{x:i===2?-80:-150,y:0});
    await app.waitUntil(()=>saved!==null && saved.weights[i]===targets[i] && app.layout(`label:${names[i]} graph`)!.width!==prior);
    const shares=app.texts().filter(t=>names.some(n=>t.startsWith(n+" "))).map(t=>Math.round(Number(t.split(" ").at(-1))*100));
    expect(shares.reduce((a,b)=>a+b,0)).toBe(30000);
  }
  const snapshot=JSON.stringify(saved);
  const revised=await open("./verified-2.js",{width:400,height:700,host:{handlers}});await revised.waitFor("Ready");
  expect(JSON.stringify(saved)).toBe(snapshot);
  expect(revised.texts().filter(t=>names.some(n=>t.startsWith(n+" ")))).toEqual(app.texts().filter(t=>names.some(n=>t.startsWith(n+" "))));
  console.log("FIXED_REVISED_IN_MEMORY",snapshot);
});
