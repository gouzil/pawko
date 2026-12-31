use pawko_album::services::{built_in_album_declarations,inspect,Availability,Location};
use std::collections::HashMap;
#[test]
fn observation_is_not_selection_or_remote() {
    let mut entries=built_in_album_declarations();
    let cap=entries[0].service.capability.clone();
    let name=entries[0].service.package.clone();
    let selected=HashMap::from([(cap.clone(),name.clone())]);
    let no_observation=HashMap::new();
    let result=inspect(&entries,&selected,&no_observation);
    assert!(result[0].selected && !result[0].effective);
    let mut remote=entries[0].clone();remote.location=Location::Remote("test-device".into());entries.push(remote);
    let seen=HashMap::from([(cap.clone(),name.clone())]);
    assert_eq!(inspect(&entries,&selected,&seen)[2].availability,Availability::Remote);
    assert!(!inspect(&entries,&selected,&seen)[2].effective);
    entries[0].enabled=false;
    assert!(!inspect(&entries,&selected,&seen)[0].effective);
    entries[0].enabled=true;entries[0].compatible=false;
    assert!(!inspect(&entries,&selected,&seen)[0].effective);
}
