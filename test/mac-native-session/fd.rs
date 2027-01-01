mod services {
    pub struct Binding { pub package_version: &'static str, pub interface_version: u32 }
    pub fn album_exporter(_: &str) -> Option<Binding> { None }
}
mod render {
    pub fn render_album(_: &[&[u8]], _: usize, _: &crate::services::Binding) -> Result<Vec<u8>, ()> { Err(()) }
}
#[path = "ffi.rs"] mod ffi;
use std::ffi::c_void;
unsafe extern "C" {
    fn pipe(fds: *mut i32) -> i32;
    fn write(fd: i32, data: *const c_void, count: usize) -> isize;
    fn read(fd: i32, data: *mut c_void, count: usize) -> isize;
    fn close(fd: i32) -> i32;
}
#[test]
fn default_fd_import_never_reads() {
    unsafe {
        let mut fds = [-1; 2]; assert_eq!(pipe(fds.as_mut_ptr()), 0);
        let sentinel = b"synthetic";
        assert_eq!(write(fds[1], sentinel.as_ptr().cast(), sentinel.len()), sentinel.len() as isize);
        let mut out = ffi::PawkoBuffer { data: std::ptr::dangling_mut(), len: 9 };
        assert_ne!(ffi::pawko_album_render_fds(fds.as_ptr(), 1, 0, 1, 1, &mut out), 0);
        assert!(out.data.is_null()); assert_eq!(out.len, 0);
        // A non-null invalid address exposes any attempt to inspect the fd array.
        assert_ne!(ffi::pawko_album_render_fds(std::ptr::dangling(), 1, 0, 1, 1, &mut out), 0);
        let mut recovered = [0u8; 9];
        assert_eq!(read(fds[0], recovered.as_mut_ptr().cast(), recovered.len()), recovered.len() as isize);
        assert_eq!(&recovered, sentinel);
        assert_eq!(close(fds[0]), 0); assert_eq!(close(fds[1]), 0);
    }
}
