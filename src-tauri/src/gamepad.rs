//! Controller input. gilrs reads the Steam Deck's built-in controls (exposed by Steam Input as
//! an Xbox-style pad) and any external pad, and turns them into UI events: d-pad and left
//! stick with key-repeat, face buttons, bumpers. Input is ignored while a game is running, so
//! playing in RetroArch never drives retroGG's menus in the background.

use gilrs::{Axis, Button, EventType, Gilrs};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
pub struct PadEvent {
    pub button: &'static str,
    pub repeat: bool,
}

const FIRST_REPEAT: Duration = Duration::from_millis(340);
const REPEAT: Duration = Duration::from_millis(95);
const STICK_ON: f32 = 0.55;
const STICK_OFF: f32 = 0.35;

fn map_button(b: Button) -> Option<&'static str> {
    Some(match b {
        Button::DPadUp => "up",
        Button::DPadDown => "down",
        Button::DPadLeft => "left",
        Button::DPadRight => "right",
        Button::South => "a",
        Button::East => "b",
        Button::West => "x",
        Button::North => "y",
        Button::LeftTrigger => "lb",
        Button::RightTrigger => "rb",
        Button::LeftTrigger2 => "lt",
        Button::RightTrigger2 => "rt",
        Button::Start => "start",
        Button::Select => "select",
        _ => return None,
    })
}

fn is_direction(b: &str) -> bool {
    matches!(b, "up" | "down" | "left" | "right")
}

/// The Steam Deck's built-in controller as the raw device (Valve 28de:1205). In Gaming Mode
/// Steam Input reads it and exposes a virtual pad instead; reading both would move twice.
fn is_raw_deck(pad: &gilrs::Gamepad) -> bool {
    pad.vendor_id() == Some(0x28de) && pad.product_id() == Some(0x1205)
}

/// `suppressed`: a game is running. `focused`: retroGG's window has focus. Input is only acted on
/// when retroGG is in front, so a pad used in another window never drives it in the background.
pub fn spawn(app: AppHandle, suppressed: Arc<AtomicBool>, focused: Arc<AtomicBool>) {
    std::thread::Builder::new()
        .name("gamepad".into())
        .spawn(move || {
            let Ok(mut gilrs) = Gilrs::new() else {
                log::warn!("gamepad support unavailable");
                return;
            };
            // Held direction (from d-pad or stick) and when it should repeat next.
            let mut held: Option<(&'static str, Instant, bool)> = None;
            let mut stick: Option<&'static str> = None;
            let emit = |b: &'static str, repeat: bool| {
                if !suppressed.load(Ordering::Relaxed) && focused.load(Ordering::Relaxed) {
                    let _ = app.emit("pad", PadEvent { button: b, repeat });
                }
            };
            loop {
                // Wake often only while a direction is held (for key repeat); otherwise sleep
                // until an event arrives, so an idle pad costs no CPU.
                let wait = if held.is_some() { 16 } else { 500 };
                if let Some(ev) = gilrs.next_event_blocking(Some(Duration::from_millis(wait))) {
                    let from_raw_deck = is_raw_deck(&gilrs.gamepad(ev.id))
                        && gilrs
                            .gamepads()
                            .any(|(id, p)| id != ev.id && p.is_connected() && !is_raw_deck(&p));
                    if from_raw_deck {
                        continue;
                    }
                    match ev.event {
                        EventType::ButtonPressed(b, _) => {
                            if let Some(name) = map_button(b) {
                                emit(name, false);
                                if is_direction(name) {
                                    held = Some((name, Instant::now() + FIRST_REPEAT, false));
                                }
                            }
                        }
                        EventType::ButtonReleased(b, _) => {
                            if let (Some(name), Some((h, _, _))) = (map_button(b), held) {
                                if name == h {
                                    held = None;
                                }
                            }
                        }
                        EventType::AxisChanged(Axis::LeftStickX | Axis::LeftStickY, _, _) => {
                            let pad = gilrs.gamepad(ev.id);
                            let x = pad.value(Axis::LeftStickX);
                            let y = pad.value(Axis::LeftStickY);
                            let dir = if x.abs().max(y.abs()) < STICK_OFF {
                                None
                            } else if x.abs() > y.abs() && x.abs() > STICK_ON {
                                Some(if x > 0.0 { "right" } else { "left" })
                            } else if y.abs() > STICK_ON {
                                Some(if y > 0.0 { "up" } else { "down" })
                            } else {
                                stick
                            };
                            if dir != stick {
                                stick = dir;
                                match dir {
                                    Some(d) => {
                                        emit(d, false);
                                        held = Some((d, Instant::now() + FIRST_REPEAT, true));
                                    }
                                    None => {
                                        if held.is_some_and(|h| h.2) {
                                            held = None;
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if let Some((name, next, from_stick)) = held {
                    if Instant::now() >= next {
                        emit(name, true);
                        held = Some((name, Instant::now() + REPEAT, from_stick));
                    }
                }
            }
        })
        .expect("gamepad thread");
}
