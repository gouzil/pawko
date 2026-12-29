//! Read-only inventory assembled from trusted native-host observations.
use std::collections::HashMap;
use crate::services::{album_exporter,Capability,Declaration,Location};

pub struct RemoteReport {pub device:String,pub services:Vec<Declaration>,pub observed:HashMap<Capability,String>}
#[derive(Clone,Debug)]
pub struct Selection {pub capability:Capability,pub package:String,pub location:Location}
#[derive(Clone,Debug)]
pub struct Entry {pub declaration:Declaration,pub selected:bool,pub actual:Option<bool>,pub installed_locally:bool}
/// Local and remote facts must be authenticated by the host; this does no I/O or activation.
pub fn discover(local:&[Declaration],local_observed:&HashMap<Capability,String>,remote:&[RemoteReport],selection:Option<&Selection>)->Result<Vec<Entry>,()> {
    fn valid(d:&Declaration)->bool {
        album_exporter(&d.service.package).is_some_and(|b|b.interface_version==d.service.capability.version &&
            b.package_version==d.package_version && d.service.capability.name=="album.export" && d.source=="built-in")
    }
    fn entry(mut d:Declaration,location:Location,observed:&HashMap<Capability,String>,selection:Option<&Selection>)->Entry {
        d.location=location.clone();let local=location==Location::Local;
        let actual=observed.get(&d.service.capability).map(|p|d.enabled && d.compatible && p==&d.service.package);
        let selected=selection.is_some_and(|s|s.location==location && s.package==d.service.package && s.capability==d.service.capability);
        Entry{declaration:d,selected,actual,installed_locally:local}
    }
    if local.iter().any(|d|!valid(d) || d.location!=Location::Local) {return Err(());}
    let mut result:Vec<_>=local.iter().cloned().map(|d|entry(d,Location::Local,local_observed,selection)).collect();
    for report in remote {
        if report.device.is_empty() || report.services.iter().any(|d|!valid(d)) {return Err(());}
        result.extend(report.services.iter().cloned().map(|d|entry(d,Location::Remote(report.device.clone()),&report.observed,selection)));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::built_in_album_declarations;
    #[test]
    fn local_and_remote_observations_never_start_or_relocate_services() {
        let mut local=built_in_album_declarations();local[0].enabled=false;local[1].compatible=false;
        let cap=local[0].service.capability.clone();let remote_service=built_in_album_declarations().remove(0);
        let selection=Selection{capability:cap.clone(),package:"画册".into(),location:Location::Remote("mac".into())};
        let reports=[RemoteReport{device:"mac".into(),services:vec![remote_service],observed:HashMap::from([(cap,"画册".into())])}];
        let entries=discover(&local,&HashMap::new(),&reports,Some(&selection)).unwrap();
        assert_eq!(entries.len(),3);assert!(!entries[0].declaration.enabled);assert!(!entries[1].declaration.compatible);
        assert_eq!(entries[0].actual,None);assert!(!entries[0].selected);assert!(entries[2].selected);
        assert_eq!(entries[2].actual,Some(true));assert!(!entries[2].installed_locally);assert_eq!(entries[2].declaration.location,Location::Remote("mac".into()));
        assert_eq!(entries[2].declaration.package_version,"1.0.0");assert!(entries[2].declaration.service.required.is_empty());
        let local_only=vec![built_in_album_declarations().remove(1)];
        let remote_only=discover(&local_only,&HashMap::new(),&reports,Some(&selection)).unwrap();
        assert!(!remote_only.iter().any(|e|e.installed_locally && e.declaration.service.package=="画册"));
        assert!(remote_only.iter().any(|e|!e.installed_locally && e.declaration.service.package=="画册" && e.actual==Some(true)));
    }
}
