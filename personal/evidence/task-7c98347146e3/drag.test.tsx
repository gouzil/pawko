import { expect, open, test } from "nsh/test";
type Input={total:number,ids:string[],weights:number[]};
function receipt(input:Input) { const n=input.weights.reduce((a,b)=>a+b,0), raw=input.weights.map(x=>x*input.total/n), amounts=raw.map(Math.floor);const rem=input.total-amounts.reduce((a,b)=>a+b,0);const ix=raw.map((x,i)=>({i,v:x-Math.floor(x)})).sort((a,b)=>b.v-a.v||a.i-b.i);for(let i=0;i<rem;i++)amounts[ix[i].i]++;return {inputs:input,amounts}; }
for(const [name,steps] of [["short",[-30]],["long",[-150]],["reverse",[-150,150]],["continuous",[-150,-150]]] as [string,number[]][]) {
  test(name+" same-start official slider and signed page",async()=>{
    const ctl=await open("./control.tsx",{width:400,height:700});
    const requests:number[]=[];
    const app=await open("./verified-1.js",{width:400,height:700,host:{handlers:{
      "pawko.split.open":(v:Input)=>receipt(v),
      "pawko.split.update":(v:Input)=>{requests.push(v.weights[0]);return receipt(v);}
    }}});
    await app.waitFor("Ready");
    for(const x of steps){
      await ctl.drag("label:control weight",{x,y:0});
      await app.drag("label:Alice weight",{x,y:0});
    }
    await app.waitFor("Ready");
    console.log("RESULT",name,"CONTROL",JSON.stringify(ctl.texts()),"REQUESTS",JSON.stringify(requests),"DISPLAY",JSON.stringify(app.texts()));
    expect(requests.length>0).toBe(true);
  });
}
