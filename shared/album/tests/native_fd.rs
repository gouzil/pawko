#[cfg(feature = "experimental-native-import")]
use base64::{engine::general_purpose::STANDARD,Engine as _};
use pawko_album::ffi::{pawko_album_render_fds,PawkoBuffer};
#[cfg(feature = "experimental-native-import")]
use pawko_album::ffi::pawko_album_buffer_free;
use std::{fs::File,io::{Seek,SeekFrom},os::fd::AsRawFd,ptr};
#[cfg(feature = "experimental-native-import")]
use std::fs::OpenOptions;

#[cfg(feature = "experimental-native-import")]
#[test]
fn authorized_read_only_descriptor_is_not_modified_or_consumed() {
    let root=std::env::temp_dir().join(format!("pawko-native-fd-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let path=root.join("photo.png");
    let source=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC").unwrap();std::fs::write(&path,&source).unwrap();
    let mut file=File::open(&path).unwrap();file.seek(SeekFrom::Start(5)).unwrap();
    let fd=file.as_raw_fd();let mut output=PawkoBuffer{data:ptr::null_mut(),len:0};
    assert_eq!(unsafe{pawko_album_render_fds(&fd,1,1,2,1,&mut output)},0);
    let html=unsafe{std::slice::from_raw_parts(output.data,output.len)};assert!(std::str::from_utf8(html).unwrap().contains("<small>#1</small>"));
    unsafe{pawko_album_buffer_free(output)};
    assert_eq!(file.stream_position().unwrap(),5);assert_eq!(std::fs::read(&path).unwrap(),source);
    let writable=OpenOptions::new().read(true).write(true).open(&path).unwrap();let fd=writable.as_raw_fd();let mut out=PawkoBuffer{data:ptr::null_mut(),len:0};
    assert_eq!(unsafe{pawko_album_render_fds(&fd,1,1,1,1,&mut out)},1);assert!(out.data.is_null());
    let folder=File::open(&root).unwrap();let fd=folder.as_raw_fd();assert_eq!(unsafe{pawko_album_render_fds(&fd,1,1,1,1,&mut out)},1);
    assert_eq!(std::fs::read(&path).unwrap(),source);drop(file);drop(writable);drop(folder);std::fs::remove_dir_all(root).unwrap();
}

#[cfg(not(feature = "experimental-native-import"))]
#[test]
fn default_descriptor_import_denies_without_reading() {
    let root=std::env::temp_dir().join(format!("pawko-deny-fd-{}",std::process::id()));
    std::fs::create_dir(&root).unwrap();let path=root.join("source");std::fs::write(&path,b"private").unwrap();
    let mut file=File::open(&path).unwrap();file.seek(SeekFrom::Start(2)).unwrap();let fd=file.as_raw_fd();let mut out=PawkoBuffer{data:ptr::null_mut(),len:0};
    assert_eq!(unsafe{pawko_album_render_fds(&fd,1,1,1,1,&mut out)},1);assert!(out.data.is_null());assert_eq!(file.stream_position().unwrap(),2);assert_eq!(std::fs::read(path).unwrap(),b"private");
    drop(file);std::fs::remove_dir_all(root).unwrap();
}
