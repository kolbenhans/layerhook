//! WoW signal: the Lotterie addon draws a marker block plus a state block in the top-left screen corner.
//! While WoW has focus, the matcher reads those two pixels and feeds `wow-state:<name>` to the rules
//! in place of the window title, so ordinary rules can switch layers on mail / auction house / chat.

const MARKER: [i32; 3] = [255, 0, 255];
// keep in sync with Lotterie.lua (LayerSignal); only 0/255 channels, mid values may get shifted by colour management
const STATES: [(&str, [i32; 3]); 4] = [
    ("mail", [255, 0, 0]),
    ("auction", [0, 0, 255]),
    ("chat", [0, 255, 0]),
    ("whisper", [255, 255, 0]),
];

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

fn decode(marker: [u8; 3], code: [u8; 3]) -> Option<&'static str> {
    if dist2(marker, MARKER) > 60 * 60 {
        return None;
    }
    STATES.iter().find(|(_, rgb)| dist2(code, *rgb) < 80 * 80).map(|(name, _)| *name)
}

#[cfg(target_os = "linux")]
pub fn read_state() -> Option<&'static str> {
    // ponytail: assumes WoW sits at the monitor's top-left (borderless); override with LAYERHOOK_WOW_ORIGIN="x,y"
    let (ox, oy) = std::env::var("LAYERHOOK_WOW_ORIGIN")
        .ok()
        .and_then(|v| v.split_once(',').and_then(|(x, y)| Some((x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?))))
        .unwrap_or((0, 0));
    // grim returns physical pixels whatever the monitor scale is, and the addon sizes its blocks in physical pixels:
    // marker centre (6,18), state centre (18,18). 40x30 logical px covers that at any scale >= 1.
    let region = format!("{ox},{oy} 40x30");
    let out = std::process::Command::new("grim").args(["-g", &region, "-t", "ppm", "-"]).output().ok()?;
    let marker = ppm_pixel(&out.stdout, 6, 18)?;
    let code = ppm_pixel(&out.stdout, 18, 18)?;
    decode(marker, code)
}

#[cfg(not(target_os = "linux"))]
pub fn read_state() -> Option<&'static str> {
    None // ponytail: Windows GetPixel reader not written yet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_ppm_and_states() {
        let (w, h) = (40, 30);
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for y in 0..h {
            for x in 0..w {
                ppm.extend(match (x, y) {
                    (6, 18) => [255, 8, 255],
                    (18, 18) => [8, 250, 5],
                    _ => [9, 9, 9],
                });
            }
        }
        let m = ppm_pixel(&ppm, 6, 18).unwrap();
        let c = ppm_pixel(&ppm, 18, 18).unwrap();
        assert_eq!(decode(m, c), Some("chat"));
        assert_eq!(decode(ppm_pixel(&ppm, 0, 0).unwrap(), c), None); // no marker, nothing drawn
        assert_eq!(decode(m, [0, 0, 0]), None);
        assert!(ppm_pixel(&ppm, 40, 0).is_none());
    }
}
