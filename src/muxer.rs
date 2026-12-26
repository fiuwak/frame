use crate::{encoder::ff, settings::HZ};
use std::path::{Path, PathBuf};
pub fn finish(dir: &Path, tracks: &[(PathBuf, u32)], attenuation: f64) -> std::io::Result<PathBuf> {
    let ext = "mp4";
    let tmp = dir.join(format!("final.{ext}"));
    let out = dir.with_extension(ext);
    let mut cmd = ff();
    if dir.join("segments.txt").exists() {
        cmd.args(["-f", "concat", "-safe", "1", "-i"])
            .arg(dir.join("segments.txt"));
    } else {
        cmd.arg("-i").arg(dir.join("video.mkv"));
    }
    for (path, hz) in tracks {
        cmd.args(["-f", "f32le", "-ar", &hz.to_string(), "-ac", "2", "-i"])
            .arg(path);
    }
    cmd.args(["-map", "0:v", "-c:v", "copy"]);
    if tracks.len() == 2 {
        cmd.args([
            "-filter_complex",
            &format!("[1:a]volume={attenuation:.8}[desktop];[desktop][2:a]amix=inputs=2:normalize=0,alimiter=limit=0.96:level=0:latency=1[m]"),
            "-map",
            "[m]",
        ]);
    } else {
        for i in 1..=tracks.len() {
            cmd.args(["-map", &format!("{i}:a")]);
        }
    }
    if !tracks.is_empty() {
        cmd.args(["-c:a", "aac", "-b:a", "192k", "-ar", &HZ.to_string()]);
    }
    let result = cmd.arg(&tmp).output()?;
    if !result.status.success() {
        return Err(std::io::Error::other(
            String::from_utf8_lossy(&result.stderr).to_string(),
        ));
    }
    if out.exists() {
        return Err(std::io::Error::other("Destination already exists"));
    }
    std::fs::rename(tmp, &out)?;
    Ok(out)
}
#[test]
fn media_pipeline() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("frame-test-{}.partial", std::process::id()));
    fs::create_dir(&dir).unwrap();
    assert!(
        ff().args([
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=60",
            "-frames:v",
            "60",
            "-c:v",
            "libx264"
        ])
        .arg(dir.join("video.mkv"))
        .status()
        .unwrap()
        .success()
    );
    let mut tracks = vec![];
    let mut meters = [
        crate::balance::Meter::new(44100),
        crate::balance::Meter::new(48000),
    ];
    for (i, rate) in [44100, 48000].into_iter().enumerate() {
        let p = dir.join(rate.to_string());
        let tone: Vec<f32> = (0..rate)
            .flat_map(|frame| {
                let x =
                    (std::f32::consts::TAU * [440., 1000.][i] * frame as f32 / rate as f32).sin();
                [x * [0.60, 0.20][i] * crate::settings::GAINS[i]; 2]
            })
            .collect();
        for packet in tone.chunks(938) {
            meters[i].push(packet);
        }
        let samples: Vec<_> = tone.iter().flat_map(|x| x.to_le_bytes()).collect();
        fs::write(&p, samples).unwrap();
        tracks.push((p, rate));
    }
    let attenuation = crate::balance::correction(&meters[0], &meters[1]);
    for single in [true, false] {
        if !single {
            fs::copy(dir.join("video.mkv"), dir.join("part0.mkv")).unwrap();
            fs::copy(dir.join("video.mkv"), dir.join("part1.mkv")).unwrap();
            fs::write(
                dir.join("segments.txt"),
                "file 'part0.mkv'\nduration 1.0\nfile 'part1.mkv'\nduration 1.0\n",
            )
            .unwrap();
            for (path, _) in &tracks {
                let samples = fs::read(path).unwrap();
                fs::write(path, samples.repeat(2)).unwrap();
            }
        }
        let file = finish(&dir, &tracks, attenuation).unwrap();
        assert!(
            ff().arg("-xerror")
                .arg("-i")
                .arg(&file)
                .args(["-map", "0", "-f", "null", "-"])
                .status()
                .unwrap()
                .success()
        );
        let info = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_streams",
                "-show_format",
                "-of",
                "json",
            ])
            .arg(&file)
            .output()
            .unwrap();
        let v: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
        assert_eq!(v["streams"].as_array().unwrap().len(), 2);
        assert_eq!(v["streams"][1]["codec_name"], "aac");
        assert!(
            (v["format"]["duration"]
                .as_str()
                .unwrap()
                .parse::<f64>()
                .unwrap()
                - if single { 1. } else { 2. })
            .abs()
                < 0.05
        );
        assert_eq!(v["streams"][1]["sample_rate"], "48000");
        let decoded = ff()
            .arg("-i")
            .arg(&file)
            .args(["-vn", "-ac", "1", "-ar", "48000", "-f", "f32le", "pipe:1"])
            .output()
            .unwrap();
        assert!(decoded.status.success());
        let amplitude = |freq: f64| {
            let (mut cos, mut sin) = (0., 0.);
            for (i, sample) in decoded
                .stdout
                .as_chunks::<4>()
                .0
                .iter()
                .skip(4800)
                .take(38400)
                .enumerate()
            {
                let x = f64::from(f32::from_le_bytes(*sample));
                let phase = std::f64::consts::TAU * freq * i as f64 / 48000.;
                cos += x * phase.cos();
                sin += x * phase.sin();
            }
            cos.hypot(sin) / 19200.
        };
        let db = 20. * (amplitude(440.) / amplitude(1000.)).log10();
        println!("AAC system relative to microphone: {db:.2} dB");
        assert!((-11.0..-8.0).contains(&db));
        fs::remove_file(file).unwrap();
    }
    fs::remove_dir_all(dir).unwrap();
}
