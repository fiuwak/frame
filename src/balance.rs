use crate::settings::GAINS;

pub struct Meter {
    window: usize,
    used: usize,
    power: f64,
    bins: [u64; 61],
}

impl Meter {
    pub fn new(rate: u32) -> Self {
        Self {
            window: (rate as usize / 10).max(1) * 2,
            used: 0,
            power: 0.,
            bins: [0; 61],
        }
    }
    pub fn push(&mut self, mut stereo: &[f32]) {
        while !stereo.is_empty() {
            let (block, rest) = stereo.split_at((self.window - self.used).min(stereo.len()));
            self.power += block.iter().map(|&v| f64::from(v * v)).sum::<f64>();
            self.used += block.len();
            if self.used == self.window {
                let mean = self.power / self.window as f64;
                // Ignore silence below -54 dBFS. Each bin is one dB of attenuation.
                if mean > 0.00000398 {
                    let bin = (-10. * mean.log10()).round().clamp(0., 60.) as usize;
                    self.bins[bin] += 1;
                }
                self.used = 0;
                self.power = 0.;
            }
            stereo = rest;
        }
    }
    fn active_level(&self) -> Option<f64> {
        let count = self.bins.iter().sum::<u64>();
        if count < 3 {
            return None;
        }
        let mut rank = count.div_ceil(10);
        for (db, &n) in self.bins.iter().enumerate() {
            if n >= rank {
                return Some(10f64.powf(-(db as f64) / 20.));
            }
            rank -= n;
        }
        None
    }
}

// Both inputs already have their fixed gain. Only attenuate the desktop further.
pub fn correction(system: &Meter, mic: &Meter) -> f64 {
    match (system.active_level(), mic.active_level()) {
        (Some(s), Some(m)) => (f64::from(GAINS[0]) * m / s).min(1.),
        _ => 1.,
    }
}

#[test]
fn no_boost_or_silence_pumping() {
    let mut system = Meter::new(48000);
    let mut mic = Meter::new(44100);
    system.push(&vec![0.01; 96000]);
    mic.push(&vec![0.; 88200]);
    assert_eq!(correction(&system, &mic), 1.);
    mic.push(&vec![0.1; 88200]);
    assert_eq!(correction(&system, &mic), 1.);
    system.push(&vec![0.1; 96000]);
    assert!((correction(&system, &mic) - 0.33).abs() < 0.001);
}
