//! The Darkness Clock — a Leptos island for the table's most Afterdark
//! resource: light. The page itself darkens as the reserves burn down.
//! State persists in localStorage so the clock survives between checks.

mod state;

use gloo_storage::{LocalStorage, Storage};
use leptos::prelude::*;
use state::{Action, LightState, SourceKind, apply};
use wasm_bindgen::prelude::*;

// Bridge to livetable.js (set up by index.html). Three modes:
//   solo  — not logged in: the original localStorage clock, private
//   watch — logged-in player: sees the table's clock live, cannot touch it
//   gm    — the DM: every tick is enqueued (offline-durable) and broadcast
#[wasm_bindgen(inline_js = r#"
export function darkness_mode() { return window.darknessMode ? window.darknessMode() : null; }
export function darkness_latest() { return window.darknessLatest ? window.darknessLatest() : null; }
export function darkness_enqueue(j) { if (window.darknessEnqueue) window.darknessEnqueue(j); }
export function darkness_pending() { return window.darknessPending ? window.darknessPending() : false; }
"#)]
extern "C" {
    fn darkness_mode() -> Option<String>;
    fn darkness_latest() -> Option<String>;
    fn darkness_enqueue(action_json: &str);
    fn darkness_pending() -> bool;
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Solo,
    Watch,
    Gm,
}

fn bridge_mode() -> Mode {
    match darkness_mode().as_deref() {
        Some("gm") => Mode::Gm,
        Some("watch") => Mode::Watch,
        _ => Mode::Solo,
    }
}

fn latest_from_bridge() -> Option<LightState> {
    let json = darkness_latest()?;
    let v: serde_json::Value = serde_json::from_str(&json).ok()?;
    serde_json::from_value(v.get("state")?.clone()).ok()
}

const STORE_KEY: &str = "afterdark-darkness-clock";

fn load() -> LightState {
    LocalStorage::get(STORE_KEY).unwrap_or_else(|_| LightState::party())
}

fn save(s: &LightState) {
    let _ = LocalStorage::set(STORE_KEY, s);
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

fn fmt_time(mins: u32) -> String {
    format!("{}h {:02}m", mins / 60, mins % 60)
}

#[component]
fn App() -> impl IntoView {
    let clock = RwSignal::new(load());
    let mode = RwSignal::new(Mode::Solo);

    // Adopt the live mode + reconcile to the table's clock. Reconcile is
    // gated on an empty action queue (the livetable contract) so a poll
    // never reverts the DM's in-flight tick.
    Effect::new(move |_| {
        let tick = gloo_timers::callback::Interval::new(1500, move || {
            let m = bridge_mode();
            if mode.get_untracked() != m {
                mode.set(m);
            }
            if m != Mode::Solo && !darkness_pending() {
                if let Some(next) = latest_from_bridge() {
                    // maybe_update: a plain update notifies every tick and
                    // rebuilds the burning list even when nothing changed.
                    clock.maybe_update(|s| {
                        if *s != next {
                            *s = next;
                            true
                        } else {
                            false
                        }
                    });
                }
            }
        });
        tick.forget();
    });

    let dispatch = move |a: Action| match mode.get_untracked() {
        // Players watch the dark; they do not command it.
        Mode::Watch => {}
        Mode::Gm => {
            if let Ok(json) = serde_json::to_string(&a) {
                darkness_enqueue(&json);
            }
            clock.update(|s| *s = apply(s.clone(), a));
        }
        Mode::Solo => clock.update(|s| {
            *s = apply(s.clone(), a);
            save(s);
        }),
    };

    let mode_attr = move || match mode.get() {
        Mode::Solo => "solo",
        Mode::Watch => "watch",
        Mode::Gm => "gm",
    };
    let mode_line = move || match mode.get() {
        Mode::Solo => "solo clock — log in and it becomes the table's",
        Mode::Watch => "the table's clock — only the DM commands the dark",
        Mode::Gm => "you command the dark — every tick reaches the party",
    };

    let level = move || clock.get().light_level();
    let mood = move || match level() {
        0 => "dark",
        1 => "dim",
        _ => "lit",
    };

    view! {
        <div class="veil-dark" data-mood=mood aria-hidden="true"></div>
        <main class="clock-app" data-mood=mood data-live=mode_attr>
            <header class="head">
                <h1>"The Darkness Clock"</h1>
                <p class="sub">"Light is a resource. The deeper the descent, the more every hour matters."</p>
            </header>

            <section class="panel">
                <h2>"Burning"</h2>
                {move || {
                    let s = clock.get();
                    if s.burning.is_empty() {
                        view! {
                            <p class="dark-line">
                                "Nothing burns. "
                                // Roster copy: keep in step with "The Dark
                                // Itself" on the party page (site-gen
                                // templates.rs) whenever the walking party
                                // changes. Darkvision: Doom, Gloomy, Sparkly,
                                // Ruby. Human and halfling: Radek, Hiram.
                                <strong>"Doom, Gloomy, Sparkly, and Ruby can see. Radek and Hiram cannot."</strong>
                            </p>
                        }.into_any()
                    } else {
                        view! {
                            <ul class="burning">
                                {s.burning.iter().enumerate().map(|(i, b)| {
                                    let label = b.kind.label();
                                    let rem = b.remaining;
                                    let is_cantrip = b.kind == SourceKind::DancingLights;
                                    view! {
                                        <li class="source">
                                            <span class="source__flame">{if is_cantrip { "✨" } else { "🔥" }}</span>
                                            <span class="source__name">{label}</span>
                                            <span class="source__rem">
                                                {if is_cantrip { "at will · concentration".to_string() } else { fmt_time(rem) }}
                                            </span>
                                            <button class="chip__x" title="extinguish" on:click=move |_| dispatch(Action::Extinguish(i))>"×"</button>
                                        </li>
                                    }
                                }).collect_view()}
                            </ul>
                        }.into_any()
                    }
                }}
            </section>

            <section class="panel">
                <h2>"Reserves"</h2>
                <div class="reserves">
                    <div class="reserve">
                        <span class="reserve__n">{move || clock.get().torches}</span>
                        <span class="reserve__k">"torches"</span>
                        <div class="btn-row">
                            <button class="btn" on:click=move |_| dispatch(Action::LightTorch)>"light 🔥"</button>
                            <button class="btn btn--sm" on:click=move |_| dispatch(Action::AddTorches(1))>"+1"</button>
                        </div>
                    </div>
                    <div class="reserve">
                        <span class="reserve__n">{move || clock.get().oil}</span>
                        <span class="reserve__k">"oil flasks"</span>
                        <div class="btn-row">
                            {move || {
                                let lamp = clock.get().lamp_is_burning();
                                if lamp {
                                    view! { <button class="btn" on:click=move |_| dispatch(Action::RefillLamp)>"refill lamp"</button> }.into_any()
                                } else {
                                    view! { <button class="btn" on:click=move |_| dispatch(Action::LightLamp)>"light lamp 🏮"</button> }.into_any()
                                }
                            }}
                            <button class="btn btn--sm" on:click=move |_| dispatch(Action::AddOil(1))>"+1"</button>
                        </div>
                    </div>
                    <div class="reserve">
                        <span class="reserve__n">"∞"</span>
                        <span class="reserve__k">"dancing lights"</span>
                        <div class="btn-row">
                            <button class="btn" on:click=move |_| dispatch(Action::ToggleDancingLights)>
                                {move || if clock.get().dancing() { "drop ✨" } else { "cast ✨" }}
                            </button>
                        </div>
                    </div>
                </div>
                <p class="hint">"The brothers' birthright is free — but it is concentration, and it tells the dark exactly where you are."</p>
            </section>

            <section class="panel">
                <h2>"The Clock"</h2>
                <p class="elapsed">"Elapsed: " <strong>{move || fmt_time(clock.get().elapsed)}</strong>
                    " · Runway: " <strong>{move || fmt_time(clock.get().runway())}</strong>
                    " of mundane light left"</p>
                <div class="btn-row">
                    <button class="btn" on:click=move |_| dispatch(Action::Advance(10))>"+10 min"</button>
                    <button class="btn" on:click=move |_| dispatch(Action::Advance(60))>"+1 hour"</button>
                    <button class="btn" on:click=move |_| dispatch(Action::Advance(480))>"+8 hours (rest)"</button>
                </div>
                <p class="hint">"Advance the clock as the table plays; burning sources gutter down."</p>
            </section>

            <footer class="foot">
                <a href="/party">"← the party"</a>
                <span class="note">{mode_line}</span>
            </footer>
        </main>
    }
}
