//! Desktop layout arithmetic for `rs-display`: changing the primary display's desktop size without touching any other
//! display's signal means only moving the other desktops so they still touch the primary one.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// `1280x960` → (1280, 960).
pub fn parse_size(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.to_ascii_lowercase().split_once('x').map(|(w, h)| (w.trim().parse().ok(), h.trim().parse().ok()))?;
    Some((w?, h?)).filter(|&(w, h): &(u32, u32)| (320..=16384).contains(&w) && (200..=16384).contains(&h))
}

/// "4:3", "16:9" … for a size, from the reduced ratio (16:10 is reported as 16:10, not 8:5).
pub fn aspect(w: u32, h: u32) -> String {
    let g = gcd(w, h);
    let (a, b) = (w / g, h / g);
    if (a, b) == (8, 5) { "16:10".into() } else { format!("{a}:{b}") }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Resize view `p` (the primary display, at 0,0) to `w`×`h`, moving the other views that sat right of or below it by the
/// size change so the desktops stay adjacent. Returns the indices of the views that moved (their signal is unchanged).
pub fn resize(views: &mut [View], p: usize, w: u32, h: u32) -> Vec<usize> {
    let old = views[p];
    let (dw, dh) = (old.w as i32 - w as i32, old.h as i32 - h as i32);
    views[p].w = w;
    views[p].h = h;
    let mut moved = vec![];
    for (i, v) in views.iter_mut().enumerate().filter(|(i, _)| *i != p) {
        let before = *v;
        if v.x >= old.x + old.w as i32 {
            v.x -= dw;
        }
        if v.y >= old.y + old.h as i32 {
            v.y -= dh;
        }
        if *v != before {
            moved.push(i);
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(parse_size("1280x960"), Some((1280, 960)));
        assert_eq!(parse_size("1440X1080"), Some((1440, 1080)));
        assert_eq!(parse_size("1280"), None);
        assert_eq!(parse_size("0x0"), None);
        assert_eq!(aspect(1280, 960), "4:3");
        assert_eq!(aspect(1920, 1080), "16:9");
        assert_eq!(aspect(1920, 1200), "16:10");
        assert_eq!(aspect(1280, 1024), "5:4");
    }

    #[test]
    fn second_display_stays_adjacent() {
        // 1920×1080 primary, 2560×1440 to its right, 1920×1080 to its left, one below
        let mut v = [
            View { x: 0, y: 0, w: 1920, h: 1080 },
            View { x: 1920, y: -200, w: 2560, h: 1440 },
            View { x: -1920, y: 0, w: 1920, h: 1080 },
            View { x: 0, y: 1080, w: 1920, h: 1080 },
        ];
        let moved = resize(&mut v, 0, 1280, 960);
        assert_eq!(v[0], View { x: 0, y: 0, w: 1280, h: 960 });
        assert_eq!((v[1].x, v[1].y), (1280, -200));
        assert_eq!((v[2].x, v[2].y), (-1920, 0), "left of the primary: untouched");
        assert_eq!((v[3].x, v[3].y), (0, 960));
        assert_eq!(moved, [1, 3]);
        // and back
        resize(&mut v, 0, 1920, 1080);
        assert_eq!((v[1].x, v[3].y), (1920, 1080));
    }
}
