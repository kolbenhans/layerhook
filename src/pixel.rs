//! WoW signal: the Lotterie addon draws a magenta marker block in the top-left screen corner whenever one of its
//! "layer" UIs is active (mail, auction house, chat, vendor quantity ...). While WoW has focus, the matcher reads
//! that pixel and uses `wow-state:active` in place of the window title, so one rule covers every state.
//! The addon's state colour block next to the marker is only a visual aid, new states need no change here.

const MARKER: [i32; 3] = [255, 0, 255];

fn dist2(a: [u8; 3], b: [i32; 3]) -> i32 {
    (0..3).map(|i| (a[i] as i32 - b[i]).pow(2)).sum()
}

/// Pixel (x, y) of a binary PPM (P6).
fn ppm_pixel(ppm: &[u8], x: usize, y: usize) -> Option<[u8; 3]> {
    let mut pos = 0;
    let mut field = || {
        while ppm.get(pos)?.is_ascii_whitespace() {
            pos += 1;
        }
        let start = pos;
        while !ppm.get(pos)?.is_ascii_whitespace() {
            pos += 1;
        }
        std::str::from_utf8(&ppm[start..pos]).ok().map(str::to_owned)
    };
    if field()? != "P6" {
        return None;
    }
    let w: usize = field()?.parse().ok()?;
    let h: usize = field()?.parse().ok()?;
    let _max = field()?;
    if x >= w || y >= h {
        return None;
    }
    let i = pos + 1 + (y * w + x) * 3;
    ppm.get(i..i + 3).map(|p| [p[0], p[1], p[2]])
}

fn is_marker(px: [u8; 3]) -> bool {
    dist2(px, MARKER) <= 60 * 60
}

#[cfg(target_os = "linux")]
pub fn read_state() -> Option<&'static str> {
    // ponytail: assumes WoW sits at the monitor's top-left (borderless); override with LAYERHOOK_WOW_ORIGIN="x,y"
    let (ox, oy) = std::env::var("LAYERHOOK_WOW_ORIGIN")
        .ok()
        .and_then(|v| v.split_once(',').and_then(|(x, y)| Some((x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?))))
        .unwrap_or((0, 0));
    // grim returns physical pixels whatever the monitor scale is, and the addon sizes its blocks in physical pixels:
    // marker centre (6,18). 40x30 logical px covers that at any scale >= 1.
    let region = format!("{ox},{oy} 40x30");
    let out = std::process::Command::new("grim").args(["-g", &region, "-t", "ppm", "-"]).output().ok()?;
    is_marker(ppm_pixel(&out.stdout, 6, 18)?).then_some("active")
}

#[cfg(not(target_os = "linux"))]
pub fn read_state() -> Option<&'static str> {
    None // ponytail: Windows GetPixel reader not written yet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_only() {
        let (w, h) = (40, 30);
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for y in 0..h {
            for x in 0..w {
                ppm.extend(if (x, y) == (6, 18) { [255, 8, 255] } else { [9, 9, 9] });
            }
        }
        assert!(is_marker(ppm_pixel(&ppm, 6, 18).unwrap()));
        assert!(!is_marker(ppm_pixel(&ppm, 0, 0).unwrap())); // nothing drawn
        assert!(ppm_pixel(&ppm, 40, 0).is_none());
    }
}
