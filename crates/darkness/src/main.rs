//! The Darkness Clock — a Leptos island for the table's most Afterdark
//! resource: light. The page itself darkens as the reserves burn down.
//! State persists in localStorage so the clock survives between checks.

mod state;

use gloo_storage::{LocalStorage, Storage};
use leptos::prelude::*;
use state::{Action, LightState, SourceKind, apply};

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
    let dispatch = move |a: Action| {
        clock.update(|s| {
            *s = apply(s.clone(), a);
            save(s);
        })
    };

    let level = move || clock.get().light_level();
    let mood = move || match level() {
        0 => "dark",
        1 => "dim",
        _ => "lit",
    };

    view! {
        <div class="veil-dark" data-mood=mood aria-hidden="true"></div>
        <main class="clock-app" data-mood=mood>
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
                                <strong>"Doom and Gloomy can see. The other three cannot."</strong>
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
                <span class="note">"seeded from the party's actual packs: 20 torches, 12 flasks, one lamp"</span>
            </footer>
        </main>
    }
}
