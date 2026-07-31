//! ambience — the Afterdark's atmosphere layer.
//!
//! A full-page canvas that makes pages breathe. Any page opts in with an
//! element carrying `data-ambience="<mood>"`; this binary (loaded as
//! /ambience/ambience.js via trunk, filehash disabled) finds it and runs.
//!
//! Moods:
//!   embers — slow orange sparks rising through the dark (/screen, /dm)
//!   motes  — pale dust drifting sideways (/dreams)
//!   pact   — a deep red breathing vignette + stray crimson sparks (Clawd,
//!            Radek — pages under contract)
//!
//! The party trick: `window.__ambienceDensity` (0..=1, default 1) scales the
//! particle population live — /screen couples it to the Darkness Clock, so
//! the TV's embers thin out as the party's torches gutter.
//!
//! Cheap by design: one canvas, one rAF loop (browsers halt rAF in hidden
//! tabs), a fixed particle pool, no allocations per frame.

use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

fn rand() -> f64 {
    js_sys::Math::random()
}

#[derive(Clone, Copy, PartialEq)]
enum Mood {
    Embers,
    Motes,
    Pact,
}

struct Particle {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    max_life: f64,
    size: f64,
    warm: f64, // 0..1 color variation
}

impl Particle {
    fn dead() -> Self {
        Particle { x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, life: 0.0, max_life: 1.0, size: 0.0, warm: 0.0 }
    }

    fn spawn(&mut self, mood: Mood, w: f64, h: f64) {
        match mood {
            Mood::Embers => {
                self.x = rand() * w;
                self.y = h + 10.0;
                self.vx = (rand() - 0.5) * 0.3;
                self.vy = -(0.35 + rand() * 0.75);
                self.max_life = 260.0 + rand() * 240.0;
                self.size = 1.0 + rand() * 2.2;
            }
            Mood::Motes => {
                self.x = rand() * w;
                self.y = rand() * h;
                self.vx = (rand() - 0.5) * 0.22;
                self.vy = (rand() - 0.5) * 0.12;
                self.max_life = 500.0 + rand() * 500.0;
                self.size = 0.7 + rand() * 1.6;
            }
            Mood::Pact => {
                self.x = rand() * w;
                self.y = h * (0.55 + rand() * 0.45);
                self.vx = (rand() - 0.5) * 0.2;
                self.vy = -(0.15 + rand() * 0.35);
                self.max_life = 300.0 + rand() * 300.0;
                self.size = 0.8 + rand() * 1.6;
            }
        }
        self.life = self.max_life;
        self.warm = rand();
    }

    fn step(&mut self, mood: Mood, t: f64) {
        self.life -= 1.0;
        self.x += self.vx + (t * 0.001 + self.y * 0.01).sin() * if mood == Mood::Motes { 0.08 } else { 0.18 };
        self.y += self.vy;
    }

    /// 0..1 fade: in fast, out slow.
    fn alpha(&self) -> f64 {
        let lived = 1.0 - self.life / self.max_life;
        if lived < 0.1 { lived / 0.1 } else { 1.0 - (lived - 0.1) / 0.9 }
    }
}

fn density() -> f64 {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"__ambienceDensity".into()).ok())
        .and_then(|v| v.as_f64())
        .map(|d| d.clamp(0.0, 1.0))
        .unwrap_or(1.0)
}

fn main() {
    console_error_panic_hook::set_once();
    let Some(document) = web_sys::window().and_then(|w| w.document()) else { return };
    let Some(host) = document.query_selector("[data-ambience]").ok().flatten() else { return };
    let mood = match host.get_attribute("data-ambience").as_deref() {
        Some("embers") => Mood::Embers,
        Some("motes") => Mood::Motes,
        Some("pact") => Mood::Pact,
        _ => return,
    };

    // The canvas: fixed overlay, additive glow, never intercepts a tap.
    let canvas: HtmlCanvasElement = document
        .create_element("canvas")
        .unwrap()
        .dyn_into()
        .unwrap();
    canvas
        .set_attribute(
            "style",
            "position:fixed;inset:0;width:100%;height:100%;pointer-events:none;z-index:0;",
        )
        .unwrap();
    document.body().unwrap().append_child(&canvas).unwrap();
    let ctx: CanvasRenderingContext2d = canvas
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();

    let pool_max: usize = match mood {
        Mood::Embers => 110,
        Mood::Motes => 90,
        Mood::Pact => 46,
    };
    let particles: Rc<RefCell<Vec<Particle>>> =
        Rc::new(RefCell::new((0..pool_max).map(|_| Particle::dead()).collect()));

    let t = Rc::new(RefCell::new(0.0_f64));
    let raf: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
    let raf2 = raf.clone();

    let frame = {
        let particles = particles.clone();
        let canvas = canvas.clone();
        move || {
            let w = web_sys::window().unwrap();
            let iw = w.inner_width().unwrap().as_f64().unwrap();
            let ih = w.inner_height().unwrap().as_f64().unwrap();
            if canvas.width() != iw as u32 || canvas.height() != ih as u32 {
                canvas.set_width(iw as u32);
                canvas.set_height(ih as u32);
            }
            let mut time = t.borrow_mut();
            *time += 1.0;

            ctx.clear_rect(0.0, 0.0, iw, ih);

            // The pact breathes: a red vignette pulsing from the page edges.
            if mood == Mood::Pact {
                let pulse = 0.045 + 0.035 * (*time * 0.013).sin();
                let grad = ctx
                    .create_radial_gradient(iw / 2.0, ih / 2.0, ih * 0.35, iw / 2.0, ih / 2.0, ih * 0.95)
                    .unwrap();
                let _ = grad.add_color_stop(0.0, "rgba(120,10,10,0)");
                let _ = grad.add_color_stop(1.0, &format!("rgba(140,12,12,{pulse:.3})"));
                ctx.set_fill_style_canvas_gradient(&grad);
                ctx.fill_rect(0.0, 0.0, iw, ih);
            }

            let live_target = (pool_max as f64 * density()).round() as usize;
            let _ = ctx.set_global_composite_operation("lighter");
            let mut alive = 0usize;
            for p in particles.borrow_mut().iter_mut() {
                if p.life <= 0.0 {
                    if alive < live_target && rand() < 0.06 {
                        p.spawn(mood, iw, ih);
                    } else {
                        continue;
                    }
                }
                alive += 1;
                p.step(mood, *time);
                let a = p.alpha();
                let (r, g, b, base) = match mood {
                    Mood::Embers => (255.0, 120.0 + p.warm * 70.0, 30.0 + p.warm * 30.0, 0.55),
                    Mood::Motes => (200.0 + p.warm * 30.0, 205.0 + p.warm * 25.0, 235.0, 0.30),
                    Mood::Pact => (215.0, 30.0 + p.warm * 30.0, 30.0, 0.50),
                };
                ctx.set_fill_style_str(&format!(
                    "rgba({},{},{},{:.3})",
                    r as u32, g as u32, b as u32, a * base
                ));
                ctx.begin_path();
                let _ = ctx.arc(p.x, p.y, p.size, 0.0, std::f64::consts::TAU);
                ctx.fill();
            }
            let _ = ctx.set_global_composite_operation("source-over");

            // Schedule the next frame (rAF halts automatically in hidden tabs).
            if let Some(cb) = raf2.borrow().as_ref() {
                let _ = w.request_animation_frame(cb.as_ref().unchecked_ref());
            }
        }
    };

    *raf.borrow_mut() = Some(Closure::new(frame));
    web_sys::window()
        .unwrap()
        .request_animation_frame(raf.borrow().as_ref().unwrap().as_ref().unchecked_ref())
        .unwrap();
}
