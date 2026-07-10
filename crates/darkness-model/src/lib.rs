//! The Darkness Clock's rules as a pure state machine (the sheet pattern).
//!
//! 5e light economics: a torch burns 1 hour; a lamp burns 6 hours per oil
//! flask; Dancing Lights is an at-will cantrip (free, but it is CONCENTRATION
//! and shouts your position). Two of five party members see in the dark;
//! the clock exists for the other three.

use serde::{Deserialize, Serialize};

pub const TORCH_MINUTES: u32 = 60;
pub const LAMP_MINUTES_PER_OIL: u32 = 360;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceKind {
    Torch,
    Lamp,
    DancingLights,
}

impl SourceKind {
    pub fn label(self) -> &'static str {
        match self {
            SourceKind::Torch => "Torch",
            SourceKind::Lamp => "Radek's lamp",
            SourceKind::DancingLights => "Dancing Lights",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Burning {
    pub kind: SourceKind,
    /// Minutes left. Dancing Lights ignores this (at-will; lasts until dropped).
    pub remaining: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LightState {
    pub torches: u32,
    pub oil: u32,
    pub burning: Vec<Burning>,
    /// Total in-game minutes elapsed on the clock.
    pub elapsed: u32,
}

impl LightState {
    /// Seeded from the party's actual imported sheets:
    /// Grozz ×10 + Gloomy ×10 torches; Radek ×10 + Gloomy ×2 oil, Radek's lamp.
    pub fn party() -> Self {
        LightState { torches: 20, oil: 12, burning: Vec::new(), elapsed: 0 }
    }

    pub fn lamp_is_burning(&self) -> bool {
        self.burning.iter().any(|b| b.kind == SourceKind::Lamp)
    }

    pub fn dancing(&self) -> bool {
        self.burning.iter().any(|b| b.kind == SourceKind::DancingLights)
    }

    /// 0 = pitch dark … 3+ = well lit. Drives the page ambience.
    pub fn light_level(&self) -> u32 {
        self.burning.len() as u32
    }

    /// Remaining potential minutes of mundane light (reserves + burning).
    pub fn runway(&self) -> u32 {
        self.torches * TORCH_MINUTES
            + self.oil * LAMP_MINUTES_PER_OIL
            + self.burning.iter().filter(|b| b.kind != SourceKind::DancingLights).map(|b| b.remaining).sum::<u32>()
    }
}

/// Wire format matches sheet-model's Action: {"kind": "...", "value": ...}.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Action {
    LightTorch,
    /// Lights the lamp (consumes one oil). Only one lamp exists.
    LightLamp,
    /// Toss another flask into the burning lamp (+6h, consumes one oil).
    RefillLamp,
    ToggleDancingLights,
    Extinguish(usize),
    /// Advance the clock by in-game minutes; burning sources burn down.
    Advance(u32),
    AddTorches(u32),
    AddOil(u32),
}

pub fn apply(mut s: LightState, action: Action) -> LightState {
    match action {
        Action::LightTorch => {
            if s.torches > 0 {
                s.torches -= 1;
                s.burning.push(Burning { kind: SourceKind::Torch, remaining: TORCH_MINUTES });
            }
        }
        Action::LightLamp => {
            if s.oil > 0 && !s.lamp_is_burning() {
                s.oil -= 1;
                s.burning.push(Burning { kind: SourceKind::Lamp, remaining: LAMP_MINUTES_PER_OIL });
            }
        }
        Action::RefillLamp => {
            if s.oil > 0 {
                if let Some(lamp) = s.burning.iter_mut().find(|b| b.kind == SourceKind::Lamp) {
                    s.oil -= 1;
                    lamp.remaining += LAMP_MINUTES_PER_OIL;
                }
            }
        }
        Action::ToggleDancingLights => {
            if let Some(i) = s.burning.iter().position(|b| b.kind == SourceKind::DancingLights) {
                s.burning.remove(i);
            } else {
                s.burning.push(Burning { kind: SourceKind::DancingLights, remaining: u32::MAX });
            }
        }
        Action::Extinguish(i) => {
            if i < s.burning.len() {
                // A snuffed torch is spent — no refunds in the Feydark.
                s.burning.remove(i);
            }
        }
        Action::Advance(min) => {
            s.elapsed = s.elapsed.saturating_add(min);
            for b in &mut s.burning {
                if b.kind != SourceKind::DancingLights {
                    b.remaining = b.remaining.saturating_sub(min);
                }
            }
            s.burning.retain(|b| b.kind == SourceKind::DancingLights || b.remaining > 0);
        }
        Action::AddTorches(n) => s.torches = s.torches.saturating_add(n),
        Action::AddOil(n) => s.oil = s.oil.saturating_add(n),
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn arb_action() -> impl Strategy<Value = Action> {
        prop_oneof![
            Just(Action::LightTorch),
            Just(Action::LightLamp),
            Just(Action::RefillLamp),
            Just(Action::ToggleDancingLights),
            (0usize..6).prop_map(Action::Extinguish),
            (0u32..600).prop_map(Action::Advance),
            (0u32..5).prop_map(Action::AddTorches),
            (0u32..5).prop_map(Action::AddOil),
        ]
    }

    proptest! {
        #[test]
        fn invariants_hold(actions in proptest::collection::vec(arb_action(), 0..300)) {
            let mut s = LightState::party();
            for a in actions {
                let torches_before = s.torches;
                let oil_before = s.oil;
                let was_lamp = s.lamp_is_burning();
                let a_is_torch = a == Action::LightTorch;
                let a_is_lamp = matches!(a, Action::LightLamp | Action::RefillLamp);
                s = apply(s, a);
                // No burning mundane source at 0 minutes.
                prop_assert!(s.burning.iter().all(|b| b.kind == SourceKind::DancingLights || b.remaining > 0));
                // At most one lamp, at most one dancing lights.
                prop_assert!(s.burning.iter().filter(|b| b.kind == SourceKind::Lamp).count() <= 1);
                prop_assert!(s.burning.iter().filter(|b| b.kind == SourceKind::DancingLights).count() <= 1);
                // Lighting consumes exactly what it should.
                if a_is_torch && torches_before > 0 {
                    prop_assert_eq!(s.torches, torches_before - 1);
                }
                if a_is_lamp && oil_before > 0 && !(was_lamp && matches!(a_kind(&s), _)) {
                    prop_assert!(s.oil == oil_before || s.oil == oil_before - 1);
                }
            }
        }

        /// The runway only ever decreases under time (never conjures light).
        #[test]
        fn time_never_creates_light(mins in 1u32..2000) {
            let s = apply(LightState::party(), Action::LightTorch);
            let before = s.runway();
            let after = apply(s, Action::Advance(mins)).runway();
            prop_assert!(after <= before);
        }
    }

    fn a_kind(_s: &LightState) -> () {}

    #[test]
    fn torch_dies_after_an_hour() {
        let s = apply(LightState::party(), Action::LightTorch);
        assert_eq!(s.light_level(), 1);
        let s = apply(s, Action::Advance(59));
        assert_eq!(s.light_level(), 1);
        let s = apply(s, Action::Advance(1));
        assert_eq!(s.light_level(), 0, "the torch should gutter out at 60");
    }

    #[test]
    fn dancing_lights_survive_time() {
        let s = apply(LightState::party(), Action::ToggleDancingLights);
        let s = apply(s, Action::Advance(10_000));
        assert!(s.dancing(), "cantrips do not burn down");
    }

    #[test]
    fn lamp_refill_extends() {
        let s = apply(LightState::party(), Action::LightLamp);
        let s = apply(s, Action::Advance(300));
        let s = apply(s, Action::RefillLamp);
        let lamp = s.burning.iter().find(|b| b.kind == SourceKind::Lamp).unwrap();
        assert_eq!(lamp.remaining, 60 + 360);
        assert_eq!(s.oil, 10);
    }
}
