/// Generates the RustIDM Pro brand icon (Obsidian/Midnight rounded square,
/// Electric Blue border & chevron, Neon Cyan shaft, Emerald base bar) as RGBA bytes.
pub fn generate_icon_rgba(size: u32) -> Vec<u8> {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;

    for y in 0..size {
        for x in 0..size {
            let px = (x as f32 + 0.5) / s;
            let py = (y as f32 + 0.5) / s;

            // Rounded rectangle mask (radius 0.22)
            let r = 0.22;
            let dx = (px - 0.5).abs() - (0.5 - r);
            let dy = (py - 0.5).abs() - (0.5 - r);
            let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - r;

            if dist > 0.0 {
                continue; // transparent outside rounded rect
            }

            // Default background: Midnight (#121624)
            let mut color = [18u8, 22, 36, 255];

            // Outer border: Electric Blue (#3B82F6)
            if dist > -0.055 {
                color = [59, 130, 246, 255];
            }

            // Emerald base bar (#10B981)
            if (0.24..=0.76).contains(&px) && (0.73..=0.81).contains(&py) {
                color = [16, 185, 129, 255];
            }

            // Neon Cyan vertical shaft (#22D3EE)
            if (px - 0.5).abs() <= 0.055 && (0.19..=0.60).contains(&py) {
                color = [34, 211, 238, 255];
            }

            // Electric Blue chevron (#3B82F6)
            let chevron_y = 0.63 - (px - 0.5).abs();
            if (0.28..=0.72).contains(&px) && (py - chevron_y).abs() <= 0.065 {
                color = [59, 130, 246, 255];
            }

            let idx = ((y * size + x) * 4) as usize;
            rgba[idx..idx + 4].copy_from_slice(&color);
        }
    }

    rgba
}
