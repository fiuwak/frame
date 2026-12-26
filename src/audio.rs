use crate::settings::GAINS;
use cpal::{SampleFormat, Stream, traits::*};
use std::{
    collections::VecDeque,
    fs::File,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Instant,
};
pub struct Sources {
    pub list: Vec<(String, Option<cpal::Device>)>,
    pub selected: usize,
}
impl Sources {
    pub fn enumerate(index: usize) -> Self {
        let h = cpal::default_host();
        let mut list = vec![("По умолчанию".to_owned(), None)];
        let devices = if index == 0 {
            h.output_devices()
        } else {
            h.input_devices()
        };
        if let Ok(devices) = devices {
            for d in devices {
                if let Ok(name) = d.name() {
                    let mut label = name.clone();
                    let mut n = 2;
                    while list.iter().any(|e| e.0 == label) {
                        label = format!("{name} ({n})");
                        n += 1;
                    }
                    list.push((label, Some(d)));
                }
            }
        }
        Self { list, selected: 0 }
    }
    pub fn device(&self) -> Option<cpal::Device> {
        self.list[self.selected].1.clone()
    }
}
#[derive(Default)]
struct Queue {
    packets: VecDeque<(Instant, Vec<f32>)>,
    error: Option<String>,
    pool: Vec<Vec<f32>>,
}
pub struct Track {
    pub meter: crate::balance::Meter,
    pub path: PathBuf,
    pub rate: u32,
    queue: Arc<Mutex<Queue>>,
    file: BufWriter<File>,
    stream: Stream,
    written: u64,
}
impl Track {
    pub fn open(
        i: usize,
        selected: Option<cpal::Device>,
        dir: &Path,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let h = cpal::default_host();
        let d = selected
            .or_else(|| {
                if i == 0 {
                    h.default_output_device()
                } else {
                    h.default_input_device()
                }
            })
            .ok_or("Audio device unavailable")?;
        let format = if i == 0 {
            d.default_output_config()?
        } else {
            d.default_input_config()?
        };
        let cfg = format.config();
        let n = cfg.channels as usize;
        let rate = cfg.sample_rate.0;
        let queue = Arc::new(Mutex::new(Queue::default()));
        let q = queue.clone();
        let err = q.clone();
        let gain = GAINS[i];
        let callback = move |e: cpal::StreamError| err.lock().unwrap().error = Some(e.to_string());
        macro_rules! listen {
            ($t:ty) => {
                d.build_input_stream(
                    &cfg,
                    move |samples: &[$t], _| {
                        let at = Instant::now();
                        let mut data = q.lock().unwrap().pool.pop().unwrap_or_default();
                        data.clear();
                        data.reserve(samples.len() / n * 2);
                        for chunk in samples.chunks_exact(n) {
                            for k in [0, 1.min(n - 1)] {
                                data.push(
                                    (cpal::Sample::to_sample::<f32>(chunk[k]) * gain)
                                        .clamp(-1., 1.),
                                )
                            }
                        }
                        let mut lock = q.lock().unwrap();
                        if lock.packets.len() >= 256 {
                            lock.packets.pop_front();
                        }
                        lock.packets.push_back((at, data));
                    },
                    callback,
                    None,
                )?
            };
        }
        let stream = match format.sample_format() {
            SampleFormat::F32 => listen!(f32),
            SampleFormat::I16 => listen!(i16),
            SampleFormat::I32 => listen!(i32),
            _ => return Err("Unsupported WASAPI format".into()),
        };
        let path = dir.join(format!("audio{i}-{rate}.f32"));
        let file = BufWriter::new(File::create(&path)?);
        stream.play()?;
        Ok(Self {
            rate,
            meter: crate::balance::Meter::new(rate),
            path,
            queue,
            file,
            stream,
            written: 0,
        })
    }
    pub fn drain(
        &mut self,
        origin: Instant,
        base: f64,
        end: f64,
        paused: bool,
    ) -> Result<(), String> {
        let mut q = self.queue.lock().unwrap();
        if let Some(e) = q.error.take() {
            return Err(e);
        }
        let mut packets = std::mem::take(&mut q.packets);
        drop(q);
        if !paused {
            for (at, data) in &packets {
                let at = *at;
                if at < origin {
                    continue;
                }
                let target =
                    ((base + (at - origin).as_secs_f64()).min(end) * self.rate as f64) as u64;
                let start = target.saturating_sub(data.len() as u64 / 2);
                if start > self.written + self.rate as u64 / 40 {
                    self.pad(start)?
                }
                let skip = if self.written > start + self.rate as u64 / 40 {
                    (self.written - start) as usize * 2
                } else {
                    0
                };
                let samples = &data[skip.min(data.len())..];
                self.meter.push(samples);
                self.file
                    .write_all(bytemuck::cast_slice(samples))
                    .map_err(|e| e.to_string())?;
                self.written += (data.len().saturating_sub(skip) / 2) as u64;
            }
        }
        let mut q = self.queue.lock().unwrap();
        let room = 16usize.saturating_sub(q.pool.len());
        q.pool
            .extend(packets.drain(..).take(room).map(|(_, buf)| buf));
        if q.packets.is_empty() {
            q.packets = packets;
        }
        Ok(())
    }
    fn pad(&mut self, to: u64) -> Result<(), String> {
        while self.written < to {
            let frames = (to - self.written).min(4096);
            self.file
                .write_all(&[0; 32768][..frames as usize * 8])
                .map_err(|e| e.to_string())?;
            self.written += frames;
        }
        Ok(())
    }
    pub fn finish(&mut self, duration: f64) -> Result<(), String> {
        let _ = self.stream.pause();
        let len = (duration * self.rate as f64) as u64;
        self.pad(len)?;
        self.file.flush().map_err(|e| e.to_string())?;
        self.file
            .get_ref()
            .set_len(len * 8)
            .map_err(|e| e.to_string())
    }
}
