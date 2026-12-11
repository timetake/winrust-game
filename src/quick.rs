//! Small rules for the quick settings in the menu.

/// The next volume level in 5 % steps (from 0.43 up: 0.45, down: 0.40).
pub fn volume_step(level: f32, up: bool) -> f32 {
    let steps = (level * 20.0).round() as i32;
    let at = (level * 20.0 - steps as f32).abs() < 0.01;
    let next = match (up, at) {
        (true, true) => steps + 1,
        (true, false) => (level * 20.0).ceil() as i32,
        (false, true) => steps - 1,
        (false, false) => (level * 20.0).floor() as i32,
    };
    next.clamp(0, 20) as f32 / 20.0
}

/// GetSystemPowerStatus fields to (percent, charging); None on a machine without a battery.
pub fn battery(ac_line: u8, flags: u8, percent: u8) -> Option<(u8, bool)> {
    (flags & 128 == 0 && flags != 255 && percent <= 100).then_some((percent, ac_line == 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_steps() {
        assert_eq!(volume_step(0.43, true), 0.45);
        assert_eq!(volume_step(0.43, false), 0.40);
        assert_eq!(volume_step(0.45, true), 0.50);
        assert_eq!(volume_step(0.0, false), 0.0);
        assert_eq!(volume_step(1.0, true), 1.0);
    }

    #[test]
    fn battery_or_none() {
        assert_eq!(battery(0, 1, 76), Some((76, false)));
        assert_eq!(battery(1, 8, 40), Some((40, true)));
        assert_eq!(battery(1, 128, 255), None); // desktop
        assert_eq!(battery(255, 255, 255), None); // unknown
    }
}
