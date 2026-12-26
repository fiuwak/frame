#[derive(Default)]
pub struct Stats {
    pub elapsed: f64,
    pub bytes: u64,
    pub message: String,
}
pub type Shared = std::sync::Arc<std::sync::Mutex<Stats>>;
