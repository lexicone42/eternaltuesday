//! Interactive character sheet — Leptos CSR spike.
//!
//! Proves the design in docs/design-leptos-character-sheet.md: a WASM island
//! whose every mutation flows through the property-tested state machine in
//! state.rs. No auth, no API — Radek from constants. Phase 2 (ttrpg portal)
//! wires the same shape to the real API + WebSocket.

mod state;

use leptos::prelude::*;
use state::{Action, SheetState, apply};

const CONDITIONS: [&str; 8] = [
    "Blinded", "Charmed", "Frightened", "Grappled", "Poisoned", "Prone", "Restrained", "Stunned",
];

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let sheet = RwSignal::new(SheetState::radek());
    let dispatch = move |a: Action| sheet.update(|s| *s = apply(s.clone(), a));

    view! {
        <main class="sheet-app">
            <header class="head">
                <h1>"Radek"</h1>
                <p class="sub">"Human · Warlock · Level 2 · " <em>"interactive sheet — forged in Rust, running as WASM"</em></p>
            </header>

            <HpPanel sheet dispatch />
            <SlotsPanel sheet dispatch />
            <ConcentrationPanel sheet dispatch />
            <ConditionsPanel sheet dispatch />
            <DeathPanel sheet dispatch />

            <footer class="foot">
                <a href="/">"← back to the dark"</a>
                <span class="note">"every rule here is a property-tested pure function"</span>
            </footer>
        </main>
    }
}

#[component]
fn HpPanel(sheet: RwSignal<SheetState>, dispatch: impl Fn(Action) + Copy + Send + Sync + 'static) -> impl IntoView {
    let pct = move || {
        let s = sheet.get();
        if s.max_hp > 0 { (s.hp as f32 / s.max_hp as f32 * 100.0).clamp(0.0, 100.0) } else { 0.0 }
    };
    let color = move || {
        let p = pct();
        if p <= 25.0 { "var(--error)" } else if p <= 50.0 { "var(--warning)" } else { "var(--success)" }
    };

    view! {
        <section class="panel">
            <h2>"Hit Points"</h2>
            <div class="hp-row">
                <span class="hp-num">{move || sheet.get().hp}</span>
                <span class="hp-sep">"/"</span>
                <span class="hp-max">{move || sheet.get().max_hp}</span>
                {move || {
                    let t = sheet.get().temp_hp;
                    (t > 0).then(|| view! { <span class="hp-temp">"+" {t} " temp"</span> })
                }}
            </div>
            <div class="bar">
                <div
                    class="bar__fill"
                    style:width=move || format!("{}%", pct())
                    style:background=color
                ></div>
            </div>
            <div class="btn-row">
                <button class="btn btn--dmg" on:click=move |_| dispatch(Action::Damage(5))>"−5"</button>
                <button class="btn btn--dmg" on:click=move |_| dispatch(Action::Damage(1))>"−1"</button>
                <button class="btn btn--heal" on:click=move |_| dispatch(Action::Heal(1))>"+1"</button>
                <button class="btn btn--heal" on:click=move |_| dispatch(Action::Heal(5))>"+5"</button>
                <button class="btn" on:click=move |_| dispatch(Action::AddTemp(5))>"+5 temp"</button>
            </div>
        </section>
    }
}

#[component]
fn SlotsPanel(sheet: RwSignal<SheetState>, dispatch: impl Fn(Action) + Copy + Send + Sync + 'static) -> impl IntoView {
    view! {
        <section class="panel">
            <h2>"Pact Slots (L1)"</h2>
            <div class="pips">
                {move || {
                    let s = sheet.get();
                    let first_expended = s.slots_total - s.slots_expended;
                    (0..s.slots_total)
                        .map(|i| {
                            let full = i < first_expended;
                            view! {
                                <button
                                    class=if full { "pip pip--full" } else { "pip" }
                                    title=if full { "expend" } else { "recover" }
                                    on:click=move |_| dispatch(Action::ToggleSlot(i))
                                ></button>
                            }
                        })
                        .collect_view()
                }}
            </div>
            <button class="btn" on:click=move |_| dispatch(Action::ShortRest)>"Short Rest ↻"</button>
            <p class="hint">"warlock: pact slots return on a short rest"</p>
        </section>
    }
}

#[component]
fn ConcentrationPanel(sheet: RwSignal<SheetState>, dispatch: impl Fn(Action) + Copy + Send + Sync + 'static) -> impl IntoView {
    view! {
        <section class="panel">
            <h2>"Concentration"</h2>
            {move || match sheet.get().concentration {
                Some(spell) => view! {
                    <p class="conc conc--on">
                        "Concentrating on " <strong>{spell}</strong>
                        <button class="chip__x" on:click=move |_| dispatch(Action::SetConcentration(None))>"×"</button>
                    </p>
                }.into_any(),
                None => view! {
                    <p class="conc">
                        "Not concentrating — "
                        <button class="btn btn--sm" on:click=move |_| dispatch(Action::SetConcentration(Some("Hex".into())))>"cast Hex"</button>
                    </p>
                }.into_any(),
            }}
            <p class="hint">"dropping to 0 HP breaks concentration — try it"</p>
        </section>
    }
}

#[component]
fn ConditionsPanel(sheet: RwSignal<SheetState>, dispatch: impl Fn(Action) + Copy + Send + Sync + 'static) -> impl IntoView {
    view! {
        <section class="panel">
            <h2>"Conditions"</h2>
            <div class="chips">
                {move || {
                    sheet.get().conditions.iter().enumerate().map(|(i, c)| {
                        let c = c.clone();
                        view! {
                            <span class="chip">
                                {c}
                                <button class="chip__x" on:click=move |_| dispatch(Action::RemoveCondition(i))>"×"</button>
                            </span>
                        }
                    }).collect_view()
                }}
            </div>
            <div class="btn-row btn-row--wrap">
                {CONDITIONS.map(|c| view! {
                    <button class="btn btn--sm" on:click=move |_| dispatch(Action::AddCondition(c.to_string()))>{c}</button>
                })}
            </div>
        </section>
    }
}

#[component]
fn DeathPanel(sheet: RwSignal<SheetState>, dispatch: impl Fn(Action) + Copy + Send + Sync + 'static) -> impl IntoView {
    view! {
        <section class="panel">
            {move || {
                let s = sheet.get();
                if !s.is_down() {
                    return view! { <p class="hint">"Death saves appear when HP hits 0."</p> }.into_any();
                }
                let verdict = if s.is_dead() {
                    Some(("dead", "The dark keeps what it is given."))
                } else if s.is_stable() {
                    Some(("stable", "Stable — unconscious, but the dark must wait."))
                } else {
                    None
                };
                view! {
                    <div>
                        <h2 class="death-title">"Death Saves"</h2>
                        <div class="death-row">
                            <span>"Successes"</span>
                            {(0..3).map(|i| {
                                let on = i < s.death_successes;
                                view! { <span class=if on { "orb orb--success" } else { "orb" }></span> }
                            }).collect_view()}
                            <button class="btn btn--sm btn--heal" on:click=move |_| dispatch(Action::DeathSuccess)>"+"</button>
                        </div>
                        <div class="death-row">
                            <span>"Failures"</span>
                            {(0..3).map(|i| {
                                let on = i < s.death_failures;
                                view! { <span class=if on { "orb orb--fail" } else { "orb" }></span> }
                            }).collect_view()}
                            <button class="btn btn--sm btn--dmg" on:click=move |_| dispatch(Action::DeathFailure)>"+"</button>
                        </div>
                        {verdict.map(|(kind, text)| view! { <p class=format!("verdict verdict--{kind}")>{text}</p> })}
                    </div>
                }.into_any()
            }}
        </section>
    }
}
