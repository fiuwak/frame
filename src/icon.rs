pub fn mark(size: usize) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (x, y) = (
                (x as f32 + 0.5) * 64. / size as f32,
                (y as f32 + 0.5) * 64. / size as f32,
            );
            let d = ((x - 32.).abs() - 18.)
                .max(0.)
                .hypot(((y - 32.).abs() - 18.).max(0.));
            let a = ((14. - d) * size as f32 / 64. + 0.5).clamp(0., 1.);
            let letter = (16.0..24.0).contains(&x) && (12.0..52.0).contains(&y)
                || (16.0..48.0).contains(&x)
                    && ((12.0..20.0).contains(&y) || (44.0..52.0).contains(&y))
                || (16.0..42.0).contains(&x) && (28.0..36.0).contains(&y);
            let v = if letter { 249 } else { 18 };
            pixels.extend([v, v, v, (255. * a) as u8]);
        }
    }
    pixels
}
