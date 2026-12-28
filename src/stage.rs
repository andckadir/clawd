//! Yengeci çizen bileşen. Her hücre düz bir dikdörtgendir, resim dosyası yoktur.

use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{gdk, glib, graphene};

use crate::anim::TURNS;
use crate::crab::{Emote, Eyes, Pose, Shape};

/// Terminaldeki yengeçle aynı oranlar: 17x10 hücre.
pub const COLS: i32 = 17;
pub const ROWS: i32 = 10;
const LEG_COLS: [i32; 4] = [2, 4, 12, 14];
const DUST: gdk::RGBA = gdk::RGBA::new(0.66, 0.66, 0.66, 1.0);

/// Ekranda çizilecek kare: sol üst köşe (piksel), hücre boyu ve duruş.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame {
    pub left: i32,
    pub top: i32,
    pub cell: i32,
    /// Sağ kenara yakın: uyku harfleri ve eşyalar taşmasın diye sola doğru çıkar.
    pub flip: bool,
    pub color: gdk::RGBA,
    pub eye_color: gdk::RGBA,
    pub pose: Pose,
}

mod imp {
    use super::*;
    use std::cell::{Cell, RefCell};

    type ResizeHandler = Box<dyn Fn(i32, i32)>;

    #[derive(Default)]
    pub struct Stage {
        pub frame: Cell<Option<Frame>>,
        pub on_resize: RefCell<Option<ResizeHandler>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Stage {
        const NAME: &'static str = "ClawdStage";
        type Type = super::Stage;
        type ParentType = gtk4::Widget;
    }

    impl ObjectImpl for Stage {}

    impl WidgetImpl for Stage {
        fn size_allocate(&self, w: i32, h: i32, _baseline: i32) {
            if let Some(f) = &*self.on_resize.borrow() {
                f(w, h);
            }
        }

        fn snapshot(&self, snapshot: &gtk4::Snapshot) {
            // GTK tamamen boş bir pencereyi yeniden çizmez ve son kareden iz kalır. Gözle
            // görülmeyen tek bir piksel, yengeç gidince ekranın temizlenmesini sağlar.
            snapshot.append_color(
                &gdk::RGBA::new(0.0, 0.0, 0.0, 0.001),
                &graphene::Rect::new(0.0, 0.0, 1.0, 1.0),
            );
            if let Some(f) = self.frame.get() {
                draw(snapshot, &f);
            }
        }
    }
}

glib::wrapper! {
    pub struct Stage(ObjectSubclass<imp::Stage>)
        @extends gtk4::Widget,
        @implements gtk4::Accessible, gtk4::Buildable, gtk4::ConstraintTarget;
}

impl Stage {
    pub fn new() -> Self {
        glib::Object::builder()
            .property("hexpand", true)
            .property("vexpand", true)
            .build()
    }

    pub fn connect_resize(&self, f: impl Fn(i32, i32) + 'static) {
        self.imp().on_resize.replace(Some(Box::new(f)));
    }

    pub fn frame(&self) -> Option<Frame> {
        self.imp().frame.get()
    }

    /// Yalnızca görüntü değiştiyse yeniden çizer. `None` ise yengeç bu ekranda değildir.
    pub fn show_frame(&self, frame: Option<Frame>) {
        if self.imp().frame.replace(frame) != frame {
            self.queue_draw();
        }
    }
}

fn draw(snapshot: &gtk4::Snapshot, f: &Frame) {
    let (body, eye) = (f.color, f.eye_color);
    let dark = gdk::RGBA::new(0.09, 0.07, 0.06, 1.0);
    let light = gdk::RGBA::new(0.98, 0.95, 0.92, 1.0);
    let c = f.cell as f32;
    // Hücre biriminde dikdörtgen.
    let rect = |x: f32, y: f32, w: f32, h: f32, color: &gdk::RGBA| {
        let r = graphene::Rect::new(
            f.left as f32 + (x * c).round(),
            f.top as f32 + (y * c).round(),
            (w * c).round(),
            (h * c).round(),
        );
        snapshot.append_color(color, &r);
    };
    let p = &f.pose;
    match p.shape {
        Shape::Front => front(&rect, f),
        // Ayakları altında kalır, gövde yere oturur.
        Shape::Squashed => {
            rect(2.0, 2.0, 13.0, 8.0, &body);
            eyes(&rect, p.eyes, p.look as f32, 2.0, &eye);
        }
        Shape::Turned(n) => {
            for (y, row) in TURNS[n as usize].iter().enumerate() {
                for (x, cell) in row.bytes().enumerate() {
                    let color = if cell == b'o' { &eye } else { &body };
                    if cell != b'.' {
                        rect(x as f32, y as f32 * 2.0, 1.0, 2.0, color);
                    }
                }
            }
        }
        Shape::Gone => {}
    }

    // Açık ve koyu duvar kâğıdında görünsün diye simgelerin koyu bir gölgesi var.
    let icon = |x: f32, y: f32, w: f32, h: f32, color: &gdk::RGBA| {
        rect(x - 0.2, y - 0.2, w + 0.4, h + 0.4, &dark);
        rect(x, y, w, h, color);
    };
    // Yandaki eşyalar ekranın kenarında öbür tarafa geçer.
    let side = |x: f32, y: f32, w: f32, h: f32, color: &gdk::RGBA| {
        rect(if f.flip { COLS as f32 - x - w } else { x }, y, w, h, color);
    };
    match p.emote {
        Emote::None => {}
        Emote::Dots(n) => {
            for i in 0..n {
                icon(5.0 + i as f32 * 3.0, -3.0, 1.0, 1.0, &light);
            }
        }
        Emote::Zzz(n) => {
            for i in 0..=n {
                let (dx, y) = (i as f32 * 2.6, -2.0 - i as f32 * 2.4);
                let x = if f.flip { 2.2 - dx } else { 13.0 + dx };
                icon(x, y, 1.8, 0.4, &light);
                icon(x + 0.7, y + 0.6, 0.5, 0.4, &light);
                icon(x, y + 1.2, 1.8, 0.4, &light);
            }
        }
        Emote::Arrow(up) => {
            let y = if up { -4.6 } else { -4.0 };
            for (x, dy, w) in [(6.0, 0.0, 5.0), (7.0, 1.0, 3.0), (8.0, 2.0, 1.0)] {
                rect(x - 0.2, y + dy - 0.2, w + 0.4, 1.4, &dark);
            }
            for (x, dy, w) in [(6.0, 0.0, 5.0), (7.0, 1.0, 3.0), (8.0, 2.0, 1.0)] {
                rect(x, y + dy, w, 1.0, &body);
            }
        }
        Emote::Dust => {
            for (x, y) in [(-1.0, 9.2), (0.0, 8.6), (16.0, 8.6), (17.0, 9.2)] {
                rect(x, y, 1.0, 0.8, &DUST);
            }
        }
        Emote::Puff => {
            for (x, y, w) in [
                (1.0, 3.0, 2.0),
                (4.0, 0.0, 3.0),
                (10.0, 1.0, 3.0),
                (14.0, 4.0, 2.0),
                (7.0, 4.0, 3.0),
                (2.0, 7.0, 3.0),
                (11.0, 7.0, 3.0),
            ] {
                rect(x, y, w, w * 0.7, &DUST);
            }
        }
        Emote::Paper(up) => {
            let y = if up { -1.0 } else { 0.0 };
            side(15.8, y - 0.2, 6.4, 7.4, &dark);
            side(16.0, y, 6.0, 7.0, &light);
            for (line, w) in [(1.0, 4.0), (2.6, 3.0), (4.2, 4.0)] {
                side(17.0, y + line, w, 0.6, &DUST);
            }
        }
        Emote::Pot(step) => pot(&side, step, &body),
    }
}

/// Önden duruş: gövde, kollar, bacaklar ve gözler.
fn front(rect: &dyn Fn(f32, f32, f32, f32, &gdk::RGBA), f: &Frame) {
    let (p, body) = (&f.pose, &f.color);
    let dy = p.drop as f32;
    rect(2.0, dy, 13.0, 8.0, body);
    rect(0.0, 4.0 + dy - p.arms[0] as f32, 2.0, 2.0, body);
    // Tencere karıştırırken kolu `pot` çizer.
    let cooking = matches!(p.emote, Emote::Pot(_));
    if !(cooking && f.flip) {
        rect(15.0, 4.0 + dy - p.arms[1] as f32, 2.0, 2.0, body);
    }
    for (col, len) in LEG_COLS.into_iter().zip(p.legs) {
        rect(col as f32, 8.0 + dy, 1.0, len as f32, body);
    }
    let look = if cooking && f.flip { -p.look } else { p.look };
    eyes(rect, p.eyes, look as f32, dy, &f.eye_color);
}

fn eyes(
    rect: &dyn Fn(f32, f32, f32, f32, &gdk::RGBA),
    eyes: Eyes,
    look: f32,
    dy: f32,
    color: &gdk::RGBA,
) {
    for (col, eyes) in [
        (4.0, if eyes == Eyes::Wink { Eyes::Open } else { eyes }),
        (12.0, if eyes == Eyes::Wink { Eyes::Closed } else { eyes }),
    ] {
        let x = col + look;
        match eyes {
            Eyes::Open | Eyes::Wink => rect(x, 2.0 + dy, 1.0, 2.0, color),
            Eyes::Up => rect(x, dy, 1.0, 2.0, color),
            Eyes::Closed => rect(x - 0.4, 3.4 + dy, 1.8, 0.6, color),
            // ^ ^
            Eyes::Happy => {
                rect(x, 2.2 + dy, 1.0, 0.8, color);
                rect(x - 0.8, 3.0 + dy, 0.8, 0.8, color);
                rect(x + 1.0, 3.0 + dy, 0.8, 0.8, color);
            }
        }
    }
}

/// Claude Code'daki "Clawd stirs a steaming pot" çizimi, aynı ölçü ve renklerle.
fn pot(side: &dyn Fn(f32, f32, f32, f32, &gdk::RGBA), step: u8, body: &gdk::RGBA) {
    let rgb = |hex: u32, alpha: f32| {
        let c = |shift: u32| ((hex >> shift) & 0xff) as f32 / 255.0;
        gdk::RGBA::new(c(16), c(8), c(0), alpha)
    };
    let (gold, metal) = (rgb(0xe9b44c, 1.0), rgb(0x94a0b0, 1.0));
    // Döngünün neresinde: 0-1.
    let turn = step as f32 / 26.0;

    for i in 0..6 {
        side(24.0 + i as f32 * 2.0, 9.0, 1.0, 1.0, &rgb(0xf59e0b, 1.0));
        side(25.0 + i as f32 * 2.0, 9.0, 1.0, 1.0, &rgb(0xef4444, 1.0));
    }
    let (sparks, color): (&[f32], _) = if (step / 3).is_multiple_of(2) {
        (&[26.0, 30.0, 33.0], rgb(0xfde047, 1.0))
    } else {
        (&[25.0, 28.0, 32.0, 34.0], rgb(0xf59e0b, 1.0))
    };
    for &x in sparks {
        side(x, 8.0, 1.0, 1.0, &color);
    }

    // Kaşık (20.5, -2.5) etrafında sallanır, ucu tencerenin içinde kalır.
    let angle = (30.0 + 12.5 * (turn * std::f32::consts::TAU).cos()).to_radians();
    for i in -2..12 {
        let (x, y) = (i as f32 * angle.cos(), i as f32 * angle.sin());
        side((20.0 + x).round(), (-3.0 + y).round(), 1.0, 1.0, &rgb(0xbe8e5c, 1.0));
    }

    for (x, y, w) in [
        (21.0, 2.0, 2.0),
        (37.0, 2.0, 2.0),
        (22.0, 3.0, 1.0),
        (21.0, 4.0, 2.0),
        (38.0, 4.0, 1.0),
        (22.0, 5.0, 1.0),
        (22.0, 6.0, 1.0),
    ] {
        side(x, y, w, 1.0, &metal);
    }
    side(23.0, 2.0, 14.0, 1.0, &gold);
    side(23.0, 3.0, 14.0, 4.0, &rgb(0x5f6b7a, 1.0));
    side(23.0, 7.0, 13.0, 1.0, &rgb(0x5f6b7a, 1.0));
    side(37.0, 3.0, 1.0, 4.0, &rgb(0x465160, 1.0));
    side(36.0, 7.0, 1.0, 1.0, &rgb(0x465160, 1.0));

    for (i, x) in [25.0, 30.0, 34.0].into_iter().enumerate() {
        if (step as usize + i * 4) % 13 > 8 {
            side(x, 1.0, 1.0, 1.0, &gold);
        }
    }
    for (i, x) in [24.0, 28.0, 32.0, 35.0].into_iter().enumerate() {
        let t = (turn + i as f32 * 0.25).fract();
        let alpha = if t < 0.2 { t * 4.25 } else { 0.85 * (1.0 - t) / 0.8 };
        let sway = (t * std::f32::consts::TAU).sin() * if i % 2 == 0 { 0.8 } else { -0.8 };
        let (x, y) = (x + sway, -1.0 - t * 9.0);
        let steam = rgb(0x9aa3ad, alpha);
        side(x + 1.0, y, 2.0, 1.0, &steam);
        side(x, y + 1.0, 4.0, 1.0, &steam);
        side(x + 1.0, y + 2.0, 2.0, 1.0, &steam);
    }

    // Kaşığı tutan kol.
    for i in 0..6 {
        side(15.0 + i as f32, 3.0 - i as f32, 2.0, 1.0, body);
        side(15.0 + i as f32, 2.0 - i as f32, 2.0, 1.0, body);
    }
}
