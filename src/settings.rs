pub const SIZES: [[u32; 2]; 6] = [
    [2560, 1440],
    [1920, 1080],
    [1280, 720],
    [854, 480],
    [640, 360],
    [426, 240],
];
pub const GAINS: [f32; 2] = [0.33, 1.0];
pub const HZ: u32 = 48000;
#[derive(Clone, Copy)]
pub struct Config {
    pub size: [u32; 2],
    pub fps: u32,
    pub mbps: u32,
}
impl Config {
    pub fn new(index: usize) -> Self {
        Self {
            size: SIZES[index],
            fps: 60,
            mbps: [24, 12, 6, 3, 2, 1][index],
        }
    }
}
#[test]
fn fixed_settings() {
    assert_eq!(SIZES.map(|s| s[1]), [1440, 1080, 720, 480, 360, 240]);
    assert_eq!(GAINS, [0.33, 1.]);
    assert_eq!(HZ, 48000);
    for (i, size) in SIZES.iter().enumerate() {
        assert_eq!(Config::new(i).size, *size);
        assert!(size.iter().all(|v| v.is_multiple_of(2)))
    }
}
