//! Test-only signer. Keys stay in this process; outputs are synthetic and public.
use nsh_package::{App, Contents, SecretKey, TrustStore, HostProfile, certify, build};
use std::{env, fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    if args.len() != 3 { return Err("expected: build1-dir build2-dir new-output-dir".into()); }
    fs::create_dir(&args[2])?;
    let root=SecretKey::generate()?; let key=SecretKey::generate()?;
    let now=SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let app="com.example.pawko.splitfixture";
    let cert=certify(&root,&key.public(),&[app.into()],now-60,now+3600);
    fs::write(args[2].join("root.pub"),root.public().to_base64())?;
    let mut trust=TrustStore::new();trust.add_root(root.public());
    for (index,dir) in args[..2].iter().enumerate() {
        let number=index as u64+1;
        let source=fs::read_to_string(dir.join("bundle.js"))?;
        let caps:serde_json::Value=serde_json::from_slice(&fs::read(dir.join("capabilities.json"))?)?;
        let contents=Contents::new(App{id:app.into(),name:"Synthetic split test".into(),version:"1.0.0".into(),build:number},source.clone()).capabilities(caps);
        let bytes=build(&contents,&key,&cert)?;let verified=trust.verify(&bytes,"")?;
        HostProfile::new("0.11.1").check(&verified.requirements)?;
        if verified.source != source { return Err("verified source mismatch".into()); }
        fs::write(args[2].join(format!("{number}.nshpkg")),bytes)?;
        fs::write(args[2].join(format!("verified-{number}.js")),verified.source)?;
        println!("build={number} verified identity={}",verified.sha256);
    }
    Ok(())
}
