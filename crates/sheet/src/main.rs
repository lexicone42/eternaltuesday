//! Interactive character sheet — Leptos CSR spike.
//!
//! Proves the design in docs/design-leptos-character-sheet.md: a WASM island
//! whose every mutation flows through the property-tested state machine in
//! state.rs. No auth, no API — Radek from constants. Phase 2 (ttrpg portal)
//! wires the same shape to the real API + WebSocket.

mod state;

use leptos::prelude::*;
use state::{Action, Recharge, SheetState, apply};
use wasm_bindgen::prelude::*;

// Bridge to the resilient JS client (assets/livetable.js, loaded by the page).
// The module owns auth, the offline queue, retry, and polling; the WASM owns
// the rules (apply) and the UI. window.sheetBoot() -> initial {slug,state};
// window.sheetLatest() -> freshest server {state,version} (from the poll);
// window.sheetEnqueue(actionJson) -> durably queue an action.
#[wasm_bindgen(inline_js = r#"
export function sheet_boot() { return window.sheetBoot ? window.sheetBoot() : null; }
export function sheet_latest() { return window.sheetLatest ? window.sheetLatest() : null; }
export function sheet_enqueue(j) { if (window.sheetEnqueue) window.sheetEnqueue(j); }
export function sheet_pending() { return window.sheetPending ? window.sheetPending() : false; }
export function sheet_glance() { return window.sheetGlance ? window.sheetGlance() : null; }
export function sheet_has_bridge() { return !!window.sheetBoot; }
"#)]
extern "C" {
    fn sheet_boot() -> Option<String>;
    fn sheet_has_bridge() -> bool;
    fn sheet_latest() -> Option<String>;
    fn sheet_enqueue(action_json: &str);
    fn sheet_pending() -> bool;
    fn sheet_glance() -> Option<String>;
}

const CONDITIONS: [&str; 15] = [
    "Blinded", "Charmed", "Deafened", "Exhaustion", "Frightened", "Grappled",
    "Incapacitated", "Invisible", "Paralyzed", "Petrified", "Poisoned", "Prone",
    "Restrained", "Stunned", "Unconscious",
];

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

/// Try to read a {slug, state} boot payload from the JS bridge.
fn boot_state() -> Option<SheetState> {
    let json = sheet_boot()?;
    let v: serde_json::Value = serde_json::from_str(&json).ok()?;
    serde_json::from_value(v.get("state")?.clone()).ok()
}

/// The freshest server {state, version} the JS poll has seen (for reconcile).
fn latest_state() -> Option<SheetState> {
    let json = sheet_latest()?;
    let v: serde_json::Value = serde_json::from_str(&json).ok()?;
    serde_json::from_value(v.get("state")?.clone()).ok()
}

/// Until the bridge has handed over the player's real sheet, adopt the first
/// state it produces — whoever it belongs to — then let the slug-guarded
/// reconcile take over. Polls fast so the loading line is brief.
fn boot_poll(sheet: RwSignal<SheetState>, booted: RwSignal<bool>) {
    if booted.get_untracked() {
        return;
    }
    if let Some(next) = latest_state().or_else(boot_state) {
        sheet.set(next);
        booted.set(true);
        return;
    }
    gloo_timers::callback::Timeout::new(200, move || boot_poll(sheet, booted)).forget();
}

#[component]
fn App() -> impl IntoView {
    // Start from whatever the bridge already loaded; fall back to the demo
    // Radek if the page is opened standalone (no auth/API). With a bridge
    // but no state yet, the demo is a placeholder that is never shown and
    // never written to: the slug guard below would otherwise keep a
    // non-Radek player on Radek's sheet for the whole session.
    let boot = boot_state();
    let booted = RwSignal::new(boot.is_some() || !sheet_has_bridge());
    let sheet = RwSignal::new(boot.unwrap_or_else(SheetState::radek));
    if !booted.get_untracked() {
        boot_poll(sheet, booted);
    }

    // The read layer: static per-character reference JSON (AC, saves, skills,
    // spells, gear) built from the imported sheets — cache-first via the
    // bridge, adopted here once it appears.
    let glance = RwSignal::new(Option::<serde_json::Value>::None);

    // If boot wasn't ready at mount, adopt it once it arrives; then keep
    // reconciling to the server's authoritative state (DM edits show up live).
    Effect::new(move |_| {
        let handle = gloo_timers::callback::Interval::new(1500, move || {
            if glance.get_untracked().is_none() {
                if let Some(txt) = sheet_glance() {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                        glance.set(Some(v));
                    }
                }
            }
            // Never revert an in-flight optimistic edit — reconcile only when
            // our action queue is empty (so external/DM changes still land).
            if sheet_pending() { return; }
            let incoming = latest_state().or_else(boot_state);
            if let Some(next) = incoming {
                if !booted.get_untracked() {
                    sheet.set(next);
                    booted.set(true);
                    return;
                }
                // Only replace when the identity matches and it actually
                // differs. maybe_update, not update: a plain update notifies
                // every tick even when nothing changed, and every nested
                // closure child (pips, counter rows, the Lay on Hands input)
                // is rebuilt from scratch — focus lost, keyboard closed.
                sheet.maybe_update(|s| {
                    if s.slug == next.slug && *s != next {
                        *s = next;
                        true
                    } else {
                        false
                    }
                });
            }
        });
        handle.forget();
    });

    // Every action: optimistic local apply + durable enqueue to the server.
    // Nothing is queued before the real sheet is in hand.
    let dispatch = move |a: Action| {
        if !booted.get_untracked() {
            return;
        }
        if let Ok(json) = serde_json::to_string(&a) {
            sheet_enqueue(&json);
        }
        sheet.update(|s| *s = apply(s.clone(), a));
    };

    let title = move || {
        let s = sheet.get();
        (s.name.clone(), s.class_line.clone())
    };

    view! {
        <main class="sheet-app">
            <header class="head">
                <h1>{move || if booted.get() { title().0 } else { "Fetching your sheet\u{2026}".to_string() }}</h1>
                <p class="sub">{move || if booted.get() { title().1 } else { String::new() }} " · " <em>"live sheet — forged in Rust, running as WASM"</em>
                    " " <span id="sync" class="sync">"○"</span></p>
            </header>

            <Show when=move || booted.get()>
            <GlanceStrip glance />
            <HpPanel sheet dispatch />
            <SlotsPanel sheet dispatch />
            <CountersPanel sheet dispatch />
            <ConcentrationPanel sheet dispatch />
            <ConditionsPanel sheet dispatch />
            <DeathPanel sheet dispatch />
            <RestPanel dispatch />
            <GlanceDetails glance dispatch />
            </Show>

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

    let amount = RwSignal::new(String::new());
    // The most-forgotten rule in live 5e, nudged: damage while concentrating
    // means a CON save, DC max(10, damage/2). Computed from the PRE-damage
    // state so breaking-at-0 doesn't hide the prompt.
    let nudge = RwSignal::new(Option::<String>::None);
    let deal = move |n: i32| {
        if let Some(spell) = sheet.get_untracked().concentration.clone() {
            nudge.set(Some(format!("CON save DC {} to keep {spell}", 10.max(n / 2))));
        } else {
            nudge.set(None);
        }
        dispatch(Action::Damage(n));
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
            {move || nudge.get().map(|n| view! { <p class="nudge">"⚡ " {n}</p> })}
            <div class="btn-row">
                <input
                    class="amt"
                    type="number"
                    inputmode="numeric"
                    min="1"
                    placeholder="amount"
                    prop:value=move || amount.get()
                    on:input=move |ev| amount.set(event_target_value(&ev))
                />
                <button class="btn btn--dmg" on:click=move |_| {
                    if let Some(n) = take_amount(amount) { deal(n); }
                }>"damage"</button>
                <button class="btn btn--heal" on:click=move |_| {
                    if let Some(n) = take_amount(amount) { nudge.set(None); dispatch(Action::Heal(n)); }
                }>"heal"</button>
                <button class="btn" on:click=move |_| {
                    if let Some(n) = take_amount(amount) { nudge.set(None); dispatch(Action::AddTemp(n)); }
                }>"temp"</button>
            </div>
            <div class="btn-row">
                <button class="btn btn--sm btn--dmg" on:click=move |_| deal(1)>"−1"</button>
                <button class="btn btn--sm btn--dmg" on:click=move |_| deal(5)>"−5"</button>
                <button class="btn btn--sm btn--heal" on:click=move |_| { nudge.set(None); dispatch(Action::Heal(1)) }>"+1"</button>
                <button class="btn btn--sm btn--heal" on:click=move |_| { nudge.set(None); dispatch(Action::Heal(5)) }>"+5"</button>
            </div>
        </section>
    }
}

/// Parse-and-clear the amount box (None on empty/invalid/nonpositive).
fn take_amount(amount: RwSignal<String>) -> Option<i32> {
    let n = amount.get_untracked().trim().parse::<i32>().ok().filter(|n| *n > 0);
    if n.is_some() {
        amount.set(String::new());
    }
    n
}

fn ordinal(n: u8) -> String {
    match n {
        1 => "1st".into(),
        2 => "2nd".into(),
        3 => "3rd".into(),
        _ => format!("{n}th"),
    }
}

#[component]
fn SlotsPanel(sheet: RwSignal<SheetState>, dispatch: impl Fn(Action) + Copy + Send + Sync + 'static) -> impl IntoView {
    view! {
        {move || {
            let s = sheet.get();
            (s.slots_total > 0 || s.is_migrated()).then(|| view! {
        <section class="panel">
            <h2>"Spell / Pact Slots"</h2>
            {move || {
                let s = sheet.get();
                if s.is_migrated() {
                    // Typed pools: one labeled pip row per level, pact distinct.
                    view! {
                        {s.spell_slots.iter().map(|l| {
                            let (level, total, expended) = (l.level, l.total, l.expended);
                            let boundary = total - expended;
                            view! {
                                <div class="slot-row">
                                    <span class="slot-row__label">{ordinal(level)}</span>
                                    <div class="pips">
                                        {(0..total).map(|i| {
                                            let full = i < boundary;
                                            view! {
                                                <button
                                                    class=if full { "pip pip--full" } else { "pip" }
                                                    title=if full { "expend" } else { "recover" }
                                                    on:click=move |_| dispatch(Action::ToggleSlotLevel { level, index: i })
                                                ></button>
                                            }
                                        }).collect_view()}
                                    </div>
                                </div>
                            }
                        }).collect_view()}
                        {s.pact.as_ref().map(|p| {
                            let (total, expended) = (p.total, p.expended);
                            let boundary = total - expended;
                            let label = format!("Pact ({})", ordinal(p.level));
                            view! {
                                <div class="slot-row slot-row--pact">
                                    <span class="slot-row__label">{label} " ↻"</span>
                                    <div class="pips">
                                        {(0..total).map(|i| {
                                            let full = i < boundary;
                                            view! {
                                                <button
                                                    class=if full { "pip pip--full pip--pact" } else { "pip pip--pact" }
                                                    title=if full { "expend" } else { "recover" }
                                                    on:click=move |_| dispatch(Action::TogglePactSlot(i))
                                                ></button>
                                            }
                                        }).collect_view()}
                                    </div>
                                </div>
                            }
                        })}
                    }.into_any()
                } else {
                    // Legacy flat pool — renders un-migrated sheets exactly as
                    // before, which makes the deploy ordering forgiving.
                    let first_expended = s.slots_total - s.slots_expended;
                    view! {
                        <div class="pips">
                            {(0..s.slots_total).map(|i| {
                                let full = i < first_expended;
                                view! {
                                    <button
                                        class=if full { "pip pip--full" } else { "pip" }
                                        title=if full { "expend" } else { "recover" }
                                        on:click=move |_| dispatch(Action::ToggleSlot(i))
                                    ></button>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }
            }}
            <p class="hint">"pact slots return on a short rest; others on a long rest"</p>
        </section>
        })}}
    }
}

#[component]
fn CountersPanel(sheet: RwSignal<SheetState>, dispatch: impl Fn(Action) + Copy + Send + Sync + 'static) -> impl IntoView {
    let amounts = RwSignal::new(std::collections::HashMap::<String, String>::new());
    view! {
        {move || (!sheet.get().counters.is_empty()).then(|| view! {
        <section class="panel">
            <h2>"Uses & Pools"</h2>
            {move || sheet.get().counters.iter().map(|c| {
                let name = c.name.clone();
                let (max, used) = (c.max, c.used);
                let glyph = match c.recharge {
                    Recharge::Long => " 🌙",
                    Recharge::ShortAll => " ↻",
                    Recharge::ShortOne => " ↻¹",
                    Recharge::None => "",
                };
                if max <= 6 {
                    // Pip row: a full pip spends, an empty pip restores. The
                    // client picks the direction; the server clamps.
                    let remaining = max - used;
                    view! {
                        <div class="slot-row">
                            <span class="slot-row__label">{name.clone()}{glyph}</span>
                            <div class="pips">
                                {(0..max).map(|i| {
                                    let full = i < remaining;
                                    let n = name.clone();
                                    view! {
                                        <button
                                            class=if full { "pip pip--full" } else { "pip" }
                                            title=if full { "spend" } else { "regain" }
                                            on:click=move |_| dispatch(if full {
                                                Action::SpendCounter { name: n.clone(), n: 1 }
                                            } else {
                                                Action::RestoreCounter { name: n.clone(), n: 1 }
                                            })
                                        ></button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                    }.into_any()
                } else {
                    // Big pools (Lay on Hands, a healer's kit): numeric spend.
                    let take = {
                        let name = name.clone();
                        move || {
                            let n = amounts.with_untracked(|m| m.get(&name).cloned())
                                .and_then(|v| v.trim().parse::<u8>().ok())
                                .unwrap_or(1)
                                .max(1);
                            amounts.update(|m| { m.remove(&name); });
                            n
                        }
                    };
                    let (spend_name, undo_name, input_name) = (name.clone(), name.clone(), name.clone());
                    let take2 = take.clone();
                    view! {
                        <div class="slot-row slot-row--pool">
                            <span class="slot-row__label">{name.clone()}{glyph} " — " {(max - used).to_string()} "/" {max.to_string()} " left"</span>
                            <input
                                class="amt"
                                type="number"
                                min="1"
                                max={max.to_string()}
                                placeholder="1"
                                prop:value=move || amounts.with(|m| m.get(&input_name).cloned().unwrap_or_default())
                                on:input={
                                    let name = name.clone();
                                    move |ev| { amounts.update(|m| { m.insert(name.clone(), event_target_value(&ev)); }); }
                                }
                            />
                            <button class="btn btn--sm btn--dmg" on:click=move |_| {
                                dispatch(Action::SpendCounter { name: spend_name.clone(), n: take() });
                            }>"spend"</button>
                            <button class="btn btn--sm" on:click=move |_| {
                                dispatch(Action::RestoreCounter { name: undo_name.clone(), n: take2() });
                            }>"undo"</button>
                        </div>
                    }.into_any()
                }
            }).collect_view()}
        </section>
        })}
    }
}

#[component]
fn ConcentrationPanel(sheet: RwSignal<SheetState>, dispatch: impl Fn(Action) + Copy + Send + Sync + 'static) -> impl IntoView {
    let conc_input = RwSignal::new(String::new());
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
                        <input
                            class="amt amt--wide"
                            type="text"
                            placeholder="spell name"
                            prop:value=move || conc_input.get()
                            on:input=move |ev| conc_input.set(event_target_value(&ev))
                        />
                        <button class="btn btn--sm" on:click=move |_| {
                            let name = conc_input.get_untracked().trim().to_string();
                            if !name.is_empty() {
                                conc_input.set(String::new());
                                dispatch(Action::SetConcentration(Some(name)));
                            }
                        }>"concentrate"</button>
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
            <div class="btn-row">
                <select
                    class="amt amt--wide"
                    on:change=move |ev| {
                        let c = event_target_value(&ev);
                        if !c.is_empty() {
                            dispatch(Action::AddCondition(c));
                        }
                    }
                    prop:value=""
                >
                    <option value="">"+ condition…"</option>
                    {CONDITIONS.map(|c| view! { <option value=c>{c}</option> })}
                </select>
            </div>
        </section>
    }
}

#[component]
fn RestPanel(dispatch: impl Fn(Action) + Copy + Send + Sync + 'static) -> impl IntoView {
    // Long Rest restores everything — one accidental tap shouldn't. Arm, then
    // confirm; disarm quietly after a few seconds.
    let armed = RwSignal::new(false);
    view! {
        <section class="panel">
            <h2>"Rest"</h2>
            <div class="btn-row">
                // Short Rest lives HERE, not in the slots panel: Grozz has no
                // slots, and his Second Wind is the party's biggest short-rest
                // beneficiary. Restore-only, so no confirm needed.
                <button class="btn" on:click=move |_| dispatch(Action::ShortRest)>"Short Rest ↻"</button>
                {move || if armed.get() {
                    view! {
                        <button class="btn btn--heal" on:click=move |_| {
                            armed.set(false);
                            dispatch(Action::LongRest);
                        }>"confirm long rest ✓"</button>
                        <button class="btn btn--sm" on:click=move |_| armed.set(false)>"cancel"</button>
                    }.into_any()
                } else {
                    view! {
                        <button class="btn" on:click=move |_| {
                            armed.set(true);
                            let armed = armed;
                            gloo_timers::callback::Timeout::new(4000, move || armed.set(false)).forget();
                        }>"Long Rest 🌙"</button>
                    }.into_any()
                }}
            </div>
            <p class="hint">"short rest: pact slots return, some abilities recover a use · long rest: everything"</p>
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

// ---------- the glance layer (read-only reference from the imported sheet) ----------

/// One die, client-side: instant, offline, honest enough for a table
/// that announces every result to the log anyway.
fn roll_die(sides: i32) -> i32 {
    (js_sys::Math::random() * sides as f64) as i32 % sides + 1
}

/// "1d10 force" / "1d4+1 piercing" -> (n, sides, flat modifier).
fn parse_dice(s: &str) -> Option<(i32, i32, i32)> {
    let tok = s.split_whitespace().next()?;
    let (n, rest) = tok.split_once('d')?;
    let n: i32 = if n.is_empty() { 1 } else { n.parse().ok()? };
    let (sides, k) = if let Some(i) = rest.find(['+', '-']) {
        (rest[..i].parse().ok()?, rest[i..].parse().ok()?)
    } else {
        (rest.parse().ok()?, 0)
    };
    ((1..=40).contains(&n) && (2..=100).contains(&sides)).then_some((n, sides, k))
}

fn fmt_mod(n: i64) -> String {
    if n >= 0 { format!("+{n}") } else { format!("\u{2212}{}", -n) }
}

fn jstr(v: &serde_json::Value) -> String {
    v.as_str().unwrap_or("\u{2014}").to_string()
}

fn jnum(v: &serde_json::Value) -> String {
    v.as_i64().map(|n| n.to_string()).unwrap_or_else(|| "\u{2014}".into())
}

/// The answers to the table's most-asked questions, one glance, zero scrolls.
#[component]
fn GlanceStrip(glance: RwSignal<Option<serde_json::Value>>) -> impl IntoView {
    view! {
        {move || glance.get().map(|g| {
            let dc = g["spell"]["dc"].as_i64();
            view! {
                <section class="panel glance-strip">
                    <div class="gtile"><span class="gtile__k">"AC"</span><span class="gtile__v">{jnum(&g["ac"])}</span></div>
                    <div class="gtile"><span class="gtile__k">"Init"</span><span class="gtile__v">{g["initiative"].as_i64().map(fmt_mod).unwrap_or_else(|| "\u{2014}".into())}</span></div>
                    <div class="gtile"><span class="gtile__k">"Speed"</span><span class="gtile__v">{jnum(&g["speed"])}</span></div>
                    <div class="gtile"><span class="gtile__k">"Pass. Perc."</span><span class="gtile__v">{jnum(&g["passive_perception"])}</span></div>
                    {dc.map(|d| view! { <div class="gtile"><span class="gtile__k">"Spell DC"</span><span class="gtile__v">{d}</span></div> })}
                    <div class="gtile"><span class="gtile__k">"Prof"</span><span class="gtile__v">{g["proficiency"].as_i64().map(fmt_mod).unwrap_or_default()}</span></div>
                </section>
            }
        })}
    }
}

/// The rest of the imported sheet, folded until needed.
#[component]
fn GlanceDetails(glance: RwSignal<Option<serde_json::Value>>, dispatch: impl Fn(Action) + Copy + Send + Sync + 'static) -> impl IntoView {
    view! {
        {move || glance.get().map(|g| {
            let abilities: Vec<_> = g["abilities"].as_array().cloned().unwrap_or_default();
            let saves: Vec<_> = g["saves"].as_array().cloned().unwrap_or_default();
            let skills: Vec<_> = g["skills"].as_array().cloned().unwrap_or_default();
            let spell = g["spell"].clone();
            let gear: Vec<_> = g["gear"].as_array().cloned().unwrap_or_default();
            let coin = g["coin"].clone();
            let imported = jstr(&g["imported"]);
            let last_roll = RwSignal::new(Option::<(String, bool)>::None);
            let attacks: Vec<_> = g["attacks"].as_array().cloned().unwrap_or_default();
            view! {
                <section class="panel">
                    <h2>"Reference"</h2>
                    {(!attacks.is_empty()).then(|| view! {
                        <div class="atk-block">
                            {move || last_roll.get().map(|(txt, crit)| view! {
                                <p class=if crit { "roll-banner roll-banner--crit" } else { "roll-banner" }>{txt}</p>
                            })}
                            {attacks.iter().map(|a| {
                                let name = a["name"].as_str().unwrap_or("?").to_string();
                                let bonus = a["bonus"].as_i64().unwrap_or(0) as i32;
                                let damage = jstr(&a["damage"]);
                                let rn = name.clone();
                                let roll_atk = move |_| {
                                    let die = roll_die(20);
                                    let total = die + bonus;
                                    let crit = die == 20;
                                    let flair = if crit { " \u{2014} the dark approves" }
                                        else if die == 1 { " \u{2014} the ugly thing looks away" } else { "" };
                                    last_roll.set(Some((format!("{rn}: {total} (d20 {die} {})", fmt_mod(bonus as i64)), crit)));
                                    dispatch(Action::Roll {
                                        name: rn.clone(), total,
                                        detail: format!("d20 {die} {}{flair}", fmt_mod(bonus as i64)),
                                    });
                                };
                                let dmg_parsed = parse_dice(&damage);
                                let (dn, dd) = (name.clone(), damage.clone());
                                let roll_dmg = move |_| {
                                    if let Some((n, sides, k)) = dmg_parsed {
                                        let rolls: Vec<i32> = (0..n).map(|_| roll_die(sides)).collect();
                                        let total: i32 = rolls.iter().sum::<i32>() + k;
                                        last_roll.set(Some((format!("{dn} damage: {total} ({dd})"), false)));
                                        dispatch(Action::Roll {
                                            name: format!("{dn} damage"), total,
                                            detail: dd.clone(),
                                        });
                                    }
                                };
                                view! {
                                    <div class="atk-row">
                                        <span class="atk-row__name">{name.clone()}</span>
                                        <span class="atk-row__math">{fmt_mod(bonus as i64)} " \u{00b7} " {damage.clone()}</span>
                                        <button class="btn btn--sm" on:click=roll_atk>"\u{1f3b2} hit"</button>
                                        {dmg_parsed.is_some().then(|| view! {
                                            <button class="btn btn--sm btn--dmg" on:click=roll_dmg>"dmg"</button>
                                        })}
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    })}
                    <div class="abil-grid">
                        {abilities.iter().map(|a| view! {
                            <div class="abil">
                                <span class="abil__k">{jstr(&a["key"])}</span>
                                <span class="abil__m">{a["mod"].as_i64().map(fmt_mod).unwrap_or_default()}</span>
                                <span class="abil__s">{jnum(&a["score"])}</span>
                            </div>
                        }).collect_view()}
                    </div>
                    <p class="saves-line">
                        "Saves: "
                        {saves.iter().map(|s| {
                            let strong = s["proficient"].as_bool().unwrap_or(false);
                            let txt = format!("{} {}", jstr(&s["key"]), s["bonus"].as_i64().map(fmt_mod).unwrap_or_default());
                            if strong { view! { <strong>{txt}" \u{00b7} "</strong> }.into_any() }
                            else { view! { <span>{txt}" \u{00b7} "</span> }.into_any() }
                        }).collect_view()}
                    </p>
                    <details class="gdetails">
                        <summary>"Skills (" {skills.len()} ")"</summary>
                        <div class="skill-grid">
                            {skills.iter().map(|s| view! {
                                <span class="skill">
                                    {jstr(&s["name"])}
                                    {if s["expertise"].as_bool().unwrap_or(false) { " \u{2605} " } else { " " }}
                                    <strong>{s["bonus"].as_i64().map(fmt_mod).unwrap_or_default()}</strong>
                                </span>
                            }).collect_view()}
                        </div>
                    </details>
                    {(!spell.is_null()).then(|| {
                        let lists: Vec<(String, Vec<serde_json::Value>)> = [
                            ("Cantrips", &spell["cantrips"]), ("Prepared", &spell["prepared"]), ("Known", &spell["known"]),
                        ].iter().map(|(t, v)| (t.to_string(), v.as_array().cloned().unwrap_or_default()))
                            .filter(|(_, l): &(String, Vec<serde_json::Value>)| !l.is_empty()).collect();
                        view! {
                            <details class="gdetails" open>
                                <summary>"Spells"
                                    {spell["attack"].as_i64().map(|a| format!(" \u{00b7} atk {}", fmt_mod(a)))}
                                    {spell["dc"].as_i64().map(|d| format!(" \u{00b7} DC {d}"))}
                                </summary>
                                {lists.into_iter().map(|(title, list)| view! {
                                    <p class="spell-line"><strong>{title}</strong></p>
                                    {list.into_iter().map(|v| {
                                        let name = v["name"].as_str().unwrap_or("?").to_string();
                                        let conc = v["concentration"].as_bool().unwrap_or(false);
                                        let known = v["time"].is_string();
                                        if known {
                                            let line = format!("{} \u{00b7} {} \u{00b7} {}",
                                                jstr(&v["time"]), jstr(&v["range"]), jstr(&v["duration"]));
                                            let summary = jstr(&v["summary"]);
                                            let slug = jstr(&v["slug"]);
                                            let cname = name.clone();
                                            view! {
                                                <details class="spellrow">
                                                    <summary>
                                                        {name.clone()}
                                                        {conc.then(|| view! { <span class="spellrow__conc">" \u{25ce}"</span> })}
                                                        {v["ritual"].as_bool().unwrap_or(false).then(|| " (ritual)")}
                                                    </summary>
                                                    <p class="spell-mini">{line}</p>
                                                    <p class="spell-mini">{summary} " " <a href=format!("/spells/{slug}") target="_blank">"full \u{2197}"</a></p>
                                                    {conc.then(|| view! {
                                                        <button class="btn btn--sm" on:click=move |_| dispatch(Action::SetConcentration(Some(cname.clone())))>
                                                            "concentrate \u{25ce}"
                                                        </button>
                                                    })}
                                                </details>
                                            }.into_any()
                                        } else {
                                            view! { <p class="spell-mini spell-mini--unknown">{name}</p> }.into_any()
                                        }
                                    }).collect_view()}
                                }).collect_view()}
                            </details>
                        }
                    })}
                    <details class="gdetails">
                        <summary>"Gear (" {gear.len()} ")"
                            {(!coin.is_null()).then(|| format!(" \u{00b7} {} gp", coin["gp"].as_u64().unwrap_or(0)))}
                        </summary>
                        <p class="spell-line">{gear.iter().map(|i| {
                            let q = i["qty"].as_u64().unwrap_or(1);
                            if q > 1 { format!("{} \u{00d7}{q}", jstr(&i["name"])) } else { jstr(&i["name"]) }
                        }).collect::<Vec<_>>().join(" \u{00b7} ")}</p>
                    </details>
                    <p class="hint">"from the imported sheet \u{00b7} " {imported}</p>
                </section>
            }
        })}
    }
}
