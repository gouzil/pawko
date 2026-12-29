use nsh_package::{App,Contents,SecretKey,TrustStore,build,certify};
use std::{env,fs,path::Path,time::{SystemTime,UNIX_EPOCH}};
fn main() -> Result<(),Box<dyn std::error::Error>> {
 let args:Vec<String>=env::args().collect();if args.len()!=3{return Err("expected input and new output directories".into());}
 let input=Path::new(&args[1]);let out=Path::new(&args[2]);fs::create_dir(out)?;
 let root=SecretKey::generate()?;let key=SecretKey::generate()?;let now=SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
 let cert=certify(&root,&key.public(),&["com.example.chat-split".into()],now-60,now+3600);
 let mut trust=TrustStore::new();trust.add_root(root.public());let caps:serde_json::Value=serde_json::from_slice(&fs::read(input.join("capabilities.json"))?)?;
 fs::write(out.join("root.pub"),root.public().to_base64())?;
 for n in 1..=2 {
  let source=fs::read_to_string(input.join(format!("bundle-{n}.js")))?;
  let contents=Contents::new(App{id:"com.example.chat-split".into(),name:"Synthetic".into(),version:"1".into(),build:n},source.clone()).capabilities(caps.clone());
  let bytes=build(&contents,&key,&cert)?;let verified=trust.verify(&bytes,"")?;
  if verified.source!=source{return Err("source mismatch".into());}
  fs::write(out.join(format!("v{n}.nshpkg")),bytes)?;fs::write(out.join(format!("verified-{n}.js")),source)?;
 }
 fs::write(out.join("capabilities.json"),serde_json::to_vec(&caps)?)?;Ok(())
}
