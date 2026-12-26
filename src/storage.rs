use std::{os::windows::ffi::OsStrExt, path::Path};
pub fn free(path: &Path) -> u64 {
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut bytes = 0;
    // SAFETY: NUL-terminated UTF-16 lives through the call. Optional outputs are null.
    unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut bytes,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
    }
    bytes
}
pub fn folder() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
        .join("Videos")
        .join("Frame")
}
