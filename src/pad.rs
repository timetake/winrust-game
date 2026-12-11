//! XInput controllers: buttons of every connected pad together, the d-pad or left stick as a direction.
use windows_sys::Win32::UI::Input::XboxController::*;
use winrust_game::nav::Dir;

pub const A: u16 = XINPUT_GAMEPAD_A;
pub const B: u16 = XINPUT_GAMEPAD_B;
pub const Y: u16 = XINPUT_GAMEPAD_Y;
pub const BACK: u16 = XINPUT_GAMEPAD_BACK;
pub const START: u16 = XINPUT_GAMEPAD_START;

const STICK: i16 = 16000;

#[derive(Default)]
pub struct Pad {
    connected: [bool; 4],
    next_probe: u64,
    buttons: u16,
}

pub struct State {
    pub buttons: u16,
    /// Buttons that went down since the last poll.
    pub pressed: u16,
    pub dir: Option<Dir>,
}

impl Pad {
    /// Empty slots are probed every 2 s only: XInputGetState on an empty slot is slow.
    pub fn poll(&mut self, now_ms: u64) -> State {
        let probe = now_ms >= self.next_probe;
        if probe {
            self.next_probe = now_ms + 2000;
        }
        let (mut buttons, mut lx, mut ly) = (0u16, 0i16, 0i16);
        for (i, connected) in self.connected.iter_mut().enumerate() {
            if !*connected && !probe {
                continue;
            }
            let mut s: XINPUT_STATE = unsafe { std::mem::zeroed() };
            *connected = unsafe { XInputGetState(i as u32, &mut s) } == 0;
            if *connected {
                buttons |= s.Gamepad.wButtons;
                if s.Gamepad.sThumbLX.unsigned_abs() > lx.unsigned_abs() {
                    lx = s.Gamepad.sThumbLX;
                }
                if s.Gamepad.sThumbLY.unsigned_abs() > ly.unsigned_abs() {
                    ly = s.Gamepad.sThumbLY;
                }
            }
        }
        let pressed = buttons & !self.buttons;
        self.buttons = buttons;
        let dir = if buttons & XINPUT_GAMEPAD_DPAD_LEFT != 0 || lx < -STICK {
            Some(Dir::Left)
        } else if buttons & XINPUT_GAMEPAD_DPAD_RIGHT != 0 || lx > STICK {
            Some(Dir::Right)
        } else if buttons & XINPUT_GAMEPAD_DPAD_UP != 0 || ly > STICK {
            Some(Dir::Up)
        } else if buttons & XINPUT_GAMEPAD_DPAD_DOWN != 0 || ly < -STICK {
            Some(Dir::Down)
        } else {
            None
        };
        State { buttons, pressed, dir }
    }
}
