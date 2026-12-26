use std::time::{Duration, Instant};

pub fn deadline(next: &mut Instant, now: Instant) -> Instant {
    if now >= *next {
        *next = now + Duration::from_millis(50);
    }
    *next
}

#[test]
fn continuous_motion_does_not_postpone_paint() {
    let start = Instant::now();
    let mut next = start;
    for ms in 0..1000 {
        assert_eq!(
            deadline(&mut next, start + Duration::from_millis(ms)),
            start + Duration::from_millis((ms / 50 + 1) * 50)
        );
    }
}
