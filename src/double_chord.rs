//! The Windows double-chord tap state machine: a chord is a key plus its
//! modifier set, and a tap is that chord held from key-down to key-up under
//! the hold cap without another key pressed in between. Two matching taps
//! inside the window fire the binding; only the second chord is swallowed.

use crate::hotkeys::Chord;

/// A modifier snapshot for a chord.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

impl Modifiers {
    fn get(&self, kind: ModifierKind) -> bool {
        match kind {
            ModifierKind::Ctrl => self.ctrl,
            ModifierKind::Alt => self.alt,
            ModifierKind::Shift => self.shift,
            ModifierKind::Win => self.win,
        }
    }

    fn set(&mut self, kind: ModifierKind, pressed: bool) {
        match kind {
            ModifierKind::Ctrl => self.ctrl = pressed,
            ModifierKind::Alt => self.alt = pressed,
            ModifierKind::Shift => self.shift = pressed,
            ModifierKind::Win => self.win = pressed,
        }
    }
}

/// One low-level keyboard event: virtual key, direction and the injected flag,
/// never a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub vk: u16,
    pub down: bool,
    pub injected: bool,
    pub at_ms: u64,
}

impl KeyEvent {
    pub fn new(vk: u16, down: bool, at_ms: u64) -> Self {
        Self {
            vk,
            down,
            injected: false,
            at_ms,
        }
    }

    pub fn injected(vk: u16, down: bool, at_ms: u64) -> Self {
        Self {
            injected: true,
            ..Self::new(vk, down, at_ms)
        }
    }
}

/// One binding: the chord to tap twice, the window between the first key-up
/// and the second key-down, and the fixed hold cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub vk: u16,
    pub modifiers: Modifiers,
    pub window_ms: u64,
}

/// A modifier virtual key, tracked by the machine itself so the callback never
/// asks the system for state (which is unreliable inside a low-level hook).
fn modifier_kind(vk: u16) -> Option<ModifierKind> {
    match vk {
        0x11 | 0xA2 | 0xA3 => Some(ModifierKind::Ctrl),
        0x12 | 0xA4 | 0xA5 => Some(ModifierKind::Alt),
        0x10 | 0xA0 | 0xA1 => Some(ModifierKind::Shift),
        0x5B | 0x5C => Some(ModifierKind::Win),
        _ => None,
    }
}

/// The message-loop callback's synchronous decision: true means the event is
/// part of the second chord and must not reach the foreground app.
pub struct TapMachine {
    binding: Binding,
    pressed: Modifiers,
    hold: Option<Hold>,
    first_up_at: Option<u64>,
    fired: bool,
}

struct Hold {
    started: u64,
    cancelled: bool,
    second: bool,
}

impl TapMachine {
    /// A hold at or beyond this duration is not a tap.
    pub const HOLD_MS: u64 = 500;

    pub fn new(binding: Binding, pressed: Modifiers) -> Self {
        Self {
            binding,
            pressed,
            hold: None,
            first_up_at: None,
            fired: false,
        }
    }

    /// Decides pass or block synchronously. Only the second chord's key-down,
    /// auto-repeats and key-up are blocked.
    pub fn on_event(&mut self, event: KeyEvent) -> bool {
        if event.injected {
            return false;
        }
        if let Some(kind) = modifier_kind(event.vk) {
            let was = self.pressed.get(kind);
            self.pressed.set(kind, event.down);
            if event.down && !was {
                // Another modifier pressed mid-hold makes it a different chord;
                // a repeated modifier key-down is not a second key.
                if let Some(hold) = &mut self.hold {
                    hold.cancelled = true;
                }
            }
            return false;
        }
        if let Some(hold) = &self.hold {
            if event.down && event.vk == self.binding.vk {
                // Auto-repeat of the held chord key: never a new tap.
                return hold.second;
            }
        }
        if event.down {
            if event.vk == self.binding.vk && self.pressed == self.binding.modifiers {
                let second = self.first_up_at.is_some_and(|up| {
                    event.at_ms >= up && event.at_ms - up <= self.binding.window_ms
                });
                if second {
                    self.first_up_at = None;
                }
                self.hold = Some(Hold {
                    started: event.at_ms,
                    cancelled: false,
                    second,
                });
                return second;
            }
            if let Some(hold) = &mut self.hold {
                // Any other key pressed during the hold cancels the tap.
                hold.cancelled = true;
            }
            return false;
        }
        if event.vk == self.binding.vk {
            if let Some(hold) = self.hold.take() {
                let held = event.at_ms.saturating_sub(hold.started);
                if !hold.cancelled && held < Self::HOLD_MS {
                    if hold.second {
                        self.fired = true;
                    } else {
                        self.first_up_at = Some(event.at_ms);
                    }
                } else if !hold.second {
                    self.first_up_at = None;
                }
                return hold.second;
            }
        }
        false
    }

    pub fn take_fired(&mut self) -> bool {
        std::mem::take(&mut self.fired)
    }
}

/// The Windows virtual key for a Settings key token, so matching never looks
/// at the character a layout would produce.
pub fn virtual_key(key: &str) -> Option<u16> {
    match key {
        "SPACE" => return Some(0x20),
        "ENTER" => return Some(0x0D),
        "TAB" => return Some(0x09),
        _ => {}
    }
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(letter), None) if letter.is_ascii_alphanumeric() => Some(letter as u16),
        _ => {
            let digits = key.strip_prefix('F')?;
            let number: u16 = digits.parse().ok()?;
            (1..=12).contains(&number).then_some(0x70 + number - 1)
        }
    }
}

/// Builds the binding for the configured chord.
pub fn binding_for(chord: &Chord, window_ms: u16) -> Option<Binding> {
    Some(Binding {
        vk: virtual_key(&chord.key)?,
        modifiers: Modifiers {
            ctrl: chord.ctrl,
            alt: chord.alt,
            shift: chord.shift,
            win: chord.win,
        },
        window_ms: u64::from(window_ms),
    })
}

#[derive(Clone, Copy)]
enum ModifierKind {
    Ctrl,
    Alt,
    Shift,
    Win,
}

#[cfg(test)]
mod tests {
    use super::{Binding, KeyEvent, Modifiers, TapMachine};

    fn ctrl_c(window_ms: u64) -> Binding {
        Binding {
            vk: 0x43,
            modifiers: Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
            window_ms,
        }
    }

    fn ctrl() -> Modifiers {
        Modifiers {
            ctrl: true,
            ..Modifiers::default()
        }
    }

    #[test]
    fn a_single_chord_passes_untouched_and_the_second_chord_is_swallowed_and_fires_once() {
        let mut machine = TapMachine::new(ctrl_c(300), ctrl());

        for (vk, down, at) in [
            (0x43, true, 0),
            (0x43, false, 40),
            (0x43, true, 100),
            (0x43, false, 140),
        ] {
            let swallow = machine.on_event(KeyEvent::new(vk, down, at));
            assert_eq!(swallow, at >= 100, "the first chord never swallows");
        }
        assert!(machine.take_fired());
        assert!(!machine.take_fired(), "firing happens once");
    }

    fn tap(machine: &mut TapMachine, down_at: u64, up_at: u64) -> (bool, bool) {
        (
            machine.on_event(KeyEvent::new(0x43, true, down_at)),
            machine.on_event(KeyEvent::new(0x43, false, up_at)),
        )
    }

    fn ctrl_down(machine: &mut TapMachine, at: u64) {
        machine.on_event(KeyEvent::new(0x11, true, at));
    }

    fn ctrl_up(machine: &mut TapMachine, at: u64) {
        machine.on_event(KeyEvent::new(0x11, false, at));
    }

    #[test]
    fn altgr_events_pass_untouched() {
        // AltGr arrives as a fake left Ctrl plus the right Alt; the
        // machine must never swallow it or its letter.
        let mut machine = TapMachine::new(ctrl_c(300), ctrl());
        for (vk, down, at) in [
            (0xA2, true, 0),
            (0xA5, true, 10),
            (0x51, true, 20),
            (0x51, false, 60),
            (0xA5, false, 70),
            (0xA2, false, 80),
        ] {
            assert!(
                !machine.on_event(KeyEvent::new(vk, down, at)),
                "AltGr events reach the focused app"
            );
        }
        assert!(!machine.take_fired());
    }

    #[test]
    fn the_window_runs_from_the_first_key_up_to_the_second_key_down_and_is_inclusive() {
        let mut inside = TapMachine::new(ctrl_c(300), ctrl());
        tap(&mut inside, 0, 40);
        let (down, up) = tap(&mut inside, 340, 380);
        assert!(
            down && up,
            "a second chord at exactly the window is swallowed"
        );
        assert!(inside.take_fired());

        let mut outside = TapMachine::new(ctrl_c(300), ctrl());
        tap(&mut outside, 0, 40);
        let (down, up) = tap(&mut outside, 341, 380);
        assert!(!down && !up, "one millisecond late passes untouched");
        assert!(!outside.take_fired());
    }

    #[test]
    fn a_hold_of_500_ms_or_more_is_not_a_tap() {
        let mut first = TapMachine::new(ctrl_c(300), ctrl());
        tap(&mut first, 0, 500);
        tap(&mut first, 520, 540);
        assert!(
            !first.take_fired(),
            "the slow first hold started no sequence"
        );

        let mut just_under = TapMachine::new(ctrl_c(300), ctrl());
        tap(&mut just_under, 0, 499);
        assert!(tap(&mut just_under, 520, 540).0);
        assert!(just_under.take_fired(), "499 ms is still under the cap");

        let mut second = TapMachine::new(ctrl_c(300), ctrl());
        tap(&mut second, 0, 40);
        let (down, up) = tap(&mut second, 100, 600);
        assert!(down, "the claimed chord's key-down is swallowed");
        assert!(up, "its key-up is swallowed even when the tap is invalid");
        assert!(!second.take_fired(), "the 500 ms second hold never fires");
    }

    #[test]
    fn the_second_chords_auto_repeats_are_swallowed_too() {
        let mut machine = TapMachine::new(ctrl_c(300), ctrl());
        tap(&mut machine, 0, 40);
        assert!(machine.on_event(KeyEvent::new(0x43, true, 100)));
        assert!(machine.on_event(KeyEvent::new(0x43, true, 120)));
        assert!(
            machine.on_event(KeyEvent::new(0x43, false, 140)),
            "the second chord's key-up is swallowed"
        );
        assert!(machine.take_fired());
    }

    #[test]
    fn a_repeated_modifier_key_down_does_not_cancel_the_hold() {
        let mut machine = TapMachine::new(ctrl_c(300), ctrl());
        machine.on_event(KeyEvent::new(0x43, true, 0));
        assert!(
            !machine.on_event(KeyEvent::new(0x11, true, 10)),
            "a modifier repeat passes"
        );
        assert!(!machine.on_event(KeyEvent::new(0x43, false, 20)));
        assert!(tap(&mut machine, 40, 60).0);
        assert!(machine.take_fired());
    }

    #[test]
    fn auto_repeat_without_a_key_up_is_one_tap_and_the_repeats_pass() {
        let mut machine = TapMachine::new(ctrl_c(300), ctrl());
        for at in [0, 20, 40, 60] {
            assert!(!machine.on_event(KeyEvent::new(0x43, true, at)));
        }
        assert!(!machine.on_event(KeyEvent::new(0x43, false, 80)));
        assert!(tap(&mut machine, 120, 140).0);
        assert!(machine.take_fired());
    }

    #[test]
    fn another_key_pressed_during_the_hold_cancels_the_tap() {
        let mut machine = TapMachine::new(ctrl_c(300), ctrl());
        assert!(!machine.on_event(KeyEvent::new(0x43, true, 0)));
        assert!(!machine.on_event(KeyEvent::new(0x58, true, 10)));
        machine.on_event(KeyEvent::new(0x58, false, 20));
        assert!(!machine.on_event(KeyEvent::new(0x43, false, 30)));
        assert!(
            !tap(&mut machine, 60, 80).0,
            "the cancelled tap was never first"
        );
        assert!(!machine.take_fired());
    }

    #[test]
    fn an_extra_modifier_pressed_during_the_hold_cancels_the_tap() {
        let mut machine = TapMachine::new(ctrl_c(300), ctrl());
        ctrl_down(&mut machine, 0);
        machine.on_event(KeyEvent::new(0x43, true, 5));
        machine.on_event(KeyEvent::new(0x10, true, 10));
        machine.on_event(KeyEvent::new(0x43, false, 20));
        let (down, _) = tap(&mut machine, 40, 60);
        assert!(!down, "the shifted chord was not the first tap");
        assert!(!machine.take_fired());
    }

    #[test]
    fn injected_events_are_ignored_and_never_touch_the_state() {
        let mut machine = TapMachine::new(ctrl_c(300), ctrl());
        tap(&mut machine, 0, 40);
        assert!(!machine.on_event(KeyEvent::injected(0x43, true, 100)));
        assert!(!machine.on_event(KeyEvent::injected(0x43, false, 120)));
        assert!(!machine.take_fired(), "an injected chord never fires");
        assert!(
            tap(&mut machine, 150, 190).0,
            "the real second chord still works"
        );
        assert!(machine.take_fired());

        let mut held = TapMachine::new(ctrl_c(300), ctrl());
        held.on_event(KeyEvent::new(0x43, true, 0));
        held.on_event(KeyEvent::injected(0x58, true, 10));
        held.on_event(KeyEvent::new(0x43, false, 20));
        assert!(
            tap(&mut held, 40, 60).0,
            "an injected key does not cancel the tap"
        );
        assert!(held.take_fired());
    }

    #[test]
    fn a_chord_with_the_wrong_modifier_set_is_rejected() {
        let mut machine = TapMachine::new(ctrl_c(300), ctrl());
        tap(&mut machine, 0, 40);
        ctrl_down(&mut machine, 60);
        machine.on_event(KeyEvent::new(0x10, true, 65));
        machine.on_event(KeyEvent::new(0x43, true, 70));
        assert!(
            !machine.on_event(KeyEvent::new(0x43, false, 80)),
            "Ctrl+Shift+C is another chord"
        );
        machine.on_event(KeyEvent::new(0x10, false, 90));
        ctrl_up(&mut machine, 95);
        ctrl_down(&mut machine, 100);
        assert!(
            tap(&mut machine, 150, 190).0,
            "the matching chord still counts as second"
        );
        assert!(machine.take_fired());
    }

    #[test]
    fn the_modifier_set_can_arrive_as_modifier_events_instead_of_a_seed() {
        let mut machine = TapMachine::new(ctrl_c(300), Modifiers::default());
        ctrl_down(&mut machine, 0);
        let (down, up) = tap(&mut machine, 5, 40);
        assert!(!down && !up, "the first tap passes untouched");
        ctrl_up(&mut machine, 45);
        assert!(!machine.take_fired(), "one tap");
        ctrl_down(&mut machine, 50);
        assert!(tap(&mut machine, 55, 90).0);
        assert!(machine.take_fired());
    }

    #[test]
    fn the_default_popup_chord_maps_to_virtual_key_c_never_to_a_character() {
        let chord = super::Chord::parse("Ctrl+C").expect("chord");
        let binding = super::binding_for(&chord, 300).expect("binding");

        assert_eq!(binding.vk, 0x43);
        assert!(binding.modifiers.ctrl);
        assert_eq!(binding.window_ms, 300);
        assert_eq!(super::virtual_key("SPACE"), Some(0x20));
        assert_eq!(super::virtual_key("F12"), Some(0x7B));
        assert_eq!(super::virtual_key("F13"), None);
    }
}
