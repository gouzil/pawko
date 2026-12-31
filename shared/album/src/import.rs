//! Read bounded copies from already-authorized native file descriptors; never write sources.
use std::{fs::File,io::{self,ErrorKind},os::unix::fs::{FileExt,MetadataExt}};
const MAX:usize=6*1024*1024;
fn invalid()->io::Error {io::Error::new(ErrorKind::InvalidData,"album source rejected")}
fn same(a:&std::fs::Metadata,b:&std::fs::Metadata)->bool {
    a.dev()==b.dev() && a.ino()==b.ino() && a.len()==b.len() && a.mtime()==b.mtime() && a.mtime_nsec()==b.mtime_nsec() && a.ctime()==b.ctime() && a.ctime_nsec()==b.ctime_nsec()
}
/// Host must acquire read authority before supplying descriptors. This does not grant permissions.
pub fn read_copies(files:&[File])->io::Result<Vec<Vec<u8>>> {
    if files.is_empty() || files.len()>60 {return Err(invalid());}
    let mut total=0usize;let mut copies=Vec::with_capacity(files.len());
    for file in files {
        let before=file.metadata()?;
        if !before.is_file() || before.len()==0 {return Err(invalid());}
        let len=usize::try_from(before.len()).map_err(|_|invalid())?;
        total=total.checked_add(len).ok_or_else(invalid)?;if total>MAX{return Err(invalid());}
        let mut data=vec![0u8;len];let mut offset=0usize;
        while offset<len {let n=file.read_at(&mut data[offset..],offset as u64)?;if n==0{return Err(invalid());}offset+=n;}
        if !same(&before,&file.metadata()?) {return Err(invalid());}
        copies.push(data);
    }
    Ok(copies)
}
