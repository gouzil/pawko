//! Native C rendering ABI. Native hosts are responsible for valid pointers and data authority.
use std::{ptr, slice};
use crate::{render::render_album, services::album_exporter};

#[repr(C)]
pub struct PawkoPhoto { pub data: *const u8, pub len: usize }
#[repr(C)]
pub struct PawkoBuffer { pub data: *mut u8, pub len: usize }

#[repr(C)]
pub struct PawkoBinding { pub package: u32, pub interface_version: u32, pub package_major: u32, pub package_minor: u32, pub package_patch: u32 }
/// Read metadata from the compiled-in registry without starting an implementation.
#[no_mangle]
pub unsafe extern "C" fn pawko_album_binding(package: u32, out: *mut PawkoBinding) -> u32 {
    if out.is_null() { return 1; }
    let name=match package { 1=>"画册", 2=>"紧凑", _=>return 1 };
    let Some(binding)=album_exporter(name) else { return 1; };
    let Ok(version)=binding.package_version.split('.').map(str::parse::<u32>).collect::<Result<Vec<_>,_>>() else { return 2; };
    if version.len()!=3 { return 2; }
    *out=PawkoBinding { package, interface_version:binding.interface_version, package_major:version[0], package_minor:version[1], package_patch:version[2] };
    0
}
/// Returns 0 on success, 1 on invalid or incompatible input, 2 on internal failure.
/// All pointers must remain valid for the duration of the call; the host must authorize the data.
#[no_mangle]
pub unsafe extern "C" fn pawko_album_render(photos: *const PawkoPhoto, count: usize, cover: usize, package: u32, interface_version: u32, out: *mut PawkoBuffer) -> u32 {
    if out.is_null() { return 1; }
    *out=PawkoBuffer { data:ptr::null_mut(), len:0 };
    if photos.is_null() || count==0 || count>60 { return 1; }
    let run=std::panic::catch_unwind(|| {
        let name=match package {1=>"画册",2=>"紧凑",_=>return None};
        let binding=album_exporter(name)?;
        if binding.interface_version!=interface_version { return None; }
        let inputs=slice::from_raw_parts(photos,count);
        let mut total=0usize;
        let mut data=Vec::with_capacity(count);
        for photo in inputs {
            total=total.checked_add(photo.len)?;
            if photo.data.is_null() || photo.len==0 || total>6*1024*1024 { return None; }
            data.push(slice::from_raw_parts(photo.data,photo.len));
        }
        render_album(&data,cover,&binding).ok()
    });
    match run {
        Ok(Some(bytes))=>{let boxed=bytes.into_boxed_slice();let len=boxed.len();let data=Box::into_raw(boxed) as *mut u8;*out=PawkoBuffer{data,len};0},
        Ok(None)=>1,
        Err(_)=>2,
    }
}
/// Release a buffer returned by pawko_album_render exactly once; never pass arbitrary memory.
#[no_mangle]
pub unsafe extern "C" fn pawko_album_buffer_free(buffer: PawkoBuffer) {
    if !buffer.data.is_null() { drop(Box::from_raw(ptr::slice_from_raw_parts_mut(buffer.data,buffer.len))); }
}
