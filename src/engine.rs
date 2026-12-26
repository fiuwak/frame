use std::{fs, io, path::PathBuf, sync::OnceLock};
static PATH: OnceLock<PathBuf> = OnceLock::new();
pub fn path() -> &'static std::path::Path {
    PATH.get().expect("engine readiness").as_path()
}
pub struct Engine(PathBuf);
impl Engine {
    pub fn prepare() -> io::Result<Self> {
        let dir = std::env::temp_dir().join(format!(
            "Frame-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir(&dir)?;
        let guard = Self(dir);
        let path = guard.0.join("ffmpeg.exe");
        let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/engine.z"));
        let mut output = fs::File::create_new(&path)?;
        io::copy(&mut flate2::read::ZlibDecoder::new(&bytes[..]), &mut output)?;
        drop(output);
        PATH.set(path)
            .map_err(|_| io::Error::other("Engine already loaded"))?;
        Ok(guard)
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("ffmpeg.exe"));
        let _ = fs::remove_dir(&self.0);
    }
}
