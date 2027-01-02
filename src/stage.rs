//! Yengeci çizen bileşen. Her hücre düz bir dikdörtgendir, resim dosyası yoktur.

use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{gdk, glib, graphene};

use crate::anim::TURNS;
use crate::crab::{Emote, Eyes, Mound, Pose, Shape};

/// Terminaldeki yengeçle aynı oranlar: 17x10 hücre.
pub const COLS: i32 = 17;
pub const ROWS: i32 = 10;
const LEG_COLS: [i32; 4] = [2, 4, 12, 14];
const DUST: gdk::RGBA = gdk::RGBA::new(0.66, 0.66, 0.66, 1.0);
/// Kumun kendisi, koyu taneleri ve ışık alan kenarı.
const SAND: [gdk::RGBA; 3] = [
    gdk::RGBA::new(0.89, 0.76, 0.53, 1.0),
    gdk::RGBA::new(0.74, 0.59, 0.37, 1.0),
    gdk::RGBA::new(0.96, 0.87, 0.68, 1.0),
];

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
    // Yengecin ortasından ölçülen bir nokta; birimi gövdenin yarısıdır.
    let point = |x: f32, y: f32| {
        let (w, h) = (COLS as f32 * c / 2.0, ROWS as f32 * c / 2.0);
        graphene::Point::new(f.left as f32 + w * (1.0 + x), f.top as f32 + h * (1.0 + y))
    };
    let back = |p: &graphene::Point| graphene::Point::new(-p.x(), -p.y());
    snapshot.save();
    if p.flex != 0 {
        // Bir yana basılınca öbür yana biraz taşar.
        let flex = p.flex as f32 / 1000.0;
        let (sx, sy) = if flex < 0.0 {
            (1.0 - flex * 0.6, 1.0 + flex)
        } else {
            (1.0 - flex * 0.8, 1.0 + flex * 0.6)
        };
        let still = point(p.anchor.0 as f32, p.anchor.1 as f32);
        snapshot.translate(&still);
        snapshot.scale(sx, sy);
        snapshot.translate(&back(&still));
    }
    if p.turn != 0 {
        let middle = point(0.0, 0.0);
        snapshot.translate(&middle);
        snapshot.rotate(p.turn as f32 / 10.0);
        snapshot.translate(&back(&middle));
    }
    match p.shape {
        Shape::Front => front(&rect, f),
        // Ayakları altında kalır, gövde yere oturur.
        Shape::Squashed => {
            rect(2.0, 2.0, 13.0, 8.0, &body);
            eyes(&rect, p.eyes, p.look as f32, 2.0, &eye);
        }
        Shape::Turned(n) => {
            let mut eye_at = vec![];
            let rows = &TURNS[n as usize];
            let is_body = |x: usize, y: usize| rows.get(y).is_some_and(|r| r.as_bytes()[x] != b'.');
            for (y, row) in rows.iter().enumerate() {
                for x in (0..COLS as usize).filter(|&x| is_body(x, y)) {
                    // Eğilince arada çizgi kalmasın diye komşusunun altına uzanır.
                    let w = if x + 1 < COLS as usize && is_body(x + 1, y) { 1.5 } else { 1.0 };
                    let h = if is_body(x, y + 1) { 2.5 } else { 2.0 };
                    rect(x as f32, y as f32 * 2.0, w, h, &body);
                }
                for (x, _) in row.bytes().enumerate().filter(|(_, cell)| *cell == b'o') {
                    eye_at.push((x as f32, y as f32 * 2.0));
                }
            }
            for (x, y) in eye_at {
                rect(x, y, 1.0, 2.0, &eye);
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
        Emote::Laptop(step) => laptop(&rect, step, &body),
    }
    snapshot.restore();

    // Kum ve toz yengeçle birlikte dönmez, zeminde kendi yerinde durur.
    let feet = (
        f.left as f32 + COLS as f32 * c / 2.0,
        (f.top + ROWS * f.cell + p.lift as i32 * f.cell / 10) as f32,
    );
    if let Some(m) = p.mound {
        mound(snapshot, feet, c, m);
    }
    for s in p.specks.iter().filter(|s| s.size > 0) {
        let size = (s.size as f32 * c / 10.0).max(1.0);
        let (x, y) = (feet.0 + s.x as f32, feet.1 - s.y as f32);
        let color = match (s.sand, s.size % 2) {
            (false, _) => DUST,
            (true, 0) => SAND[0],
            (true, _) => SAND[1],
        };
        let r = graphene::Rect::new((x - size / 2.0).round(), (y - size).round(), size, size);
        snapshot.append_color(&color, &r);
    }
}

/// Basamak basamak yükselen kum tümseği. Yengecin önünde durur.
fn mound(snapshot: &gtk4::Snapshot, feet: (f32, f32), c: f32, m: Mound) {
    const ROW: f32 = 0.6;
    const HEIGHT: f32 = 3.0;
    let height = HEIGHT * m.height as f32 / 100.0;
    let (x, floor) = (feet.0 + m.x as f32, feet.1 - m.y as f32);
    let rect = |left: f32, up: f32, w: f32, h: f32, color: &gdk::RGBA| {
        let (left, top) = ((x + left * c).round(), (floor - up * c).round());
        let r = graphene::Rect::new(left, top, (w * c).round(), (h * c).ceil());
        snapshot.append_color(color, &r);
    };
    let rows = (height / ROW).ceil() as i32;
    for i in 0..rows {
        let up = (i as f32 * ROW + ROW).min(height);
        let width = |up: f32| {
            let part = (up / height).clamp(0.0, 1.0);
            // Etekleri yayvan, tepesi yuvarlak.
            (4.0 + 11.0 * (height / HEIGHT).sqrt()) * (1.0 - part * part).sqrt().max(0.3)
                + 3.0 * (1.0 - part).powi(3)
        };
        let half = width(i as f32 * ROW);
        rect(-half, up, half * 2.0, ROW, &SAND[0]);
        // Üstteki basamağın örtmediği kenar ışık alır.
        let next = if i + 1 < rows { width(up) } else { 0.0 };
        rect(-half, up, half - next, ROW * 0.4, &SAND[2]);
        rect(next, up, half - next, ROW * 0.4, &SAND[2]);
    }
    for (left, up) in [(-9.0, 0.9), (-5.0, 2.1), (-1.5, 1.2), (2.0, 2.5), (5.5, 1.0), (9.5, 1.5)] {
        if up < height * 0.75 {
            rect(left, up, 0.8, 0.5, &SAND[1]);
        }
    }
}

/// Önden duruş: gövde, kollar, bacaklar ve gözler.
fn front(rect: &dyn Fn(f32, f32, f32, f32, &gdk::RGBA), f: &Frame) {
    let (p, body) = (&f.pose, &f.color);
    let dy = p.drop as f32;
    rect(2.0, dy, 13.0, 8.0, body);
    // Kollar ve bacaklar gövdenin altına uzanır: eğilince arada çizgi kalmaz.
    rect(0.0, 4.0 + dy - p.arms[0] as f32, 3.0, 2.0, body);
    rect(14.0, 4.0 + dy - p.arms[1] as f32, 3.0, 2.0, body);
    for (col, len) in LEG_COLS.into_iter().zip(p.legs).filter(|(_, len)| *len > 0) {
        rect(col as f32, 7.0 + dy, 1.0, 1.0 + len as f32, body);
    }
    eyes(rect, p.eyes, p.look as f32, dy, &f.eye_color);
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
            // > <
            Eyes::Ouch => {
                let (tip, ends) = if col < 8.0 { (x + 0.6, x - 0.2) } else { (x - 0.2, x + 0.6) };
                rect(tip, 2.8 + dy, 0.8, 0.8, color);
                rect(ends, 2.0 + dy, 0.8, 0.8, color);
                rect(ends, 3.6 + dy, 0.8, 0.8, color);
            }
        }
    }
}

/// Önünde, arkası bize dönük açık bir laptop. Yanlarından yazdığı kod parçacıkları uçuşur.
fn laptop(rect: &dyn Fn(f32, f32, f32, f32, &gdk::RGBA), step: u8, body: &gdk::RGBA) {
    let rgb = |hex: u32, alpha: f32| {
        let c = |shift: u32| ((hex >> shift) & 0xff) as f32 / 255.0;
        gdk::RGBA::new(c(16), c(8), c(0), alpha)
    };
    // Döngünün neresinde: 0-1.
    let turn = step as f32 / 24.0;
    for (i, (x, w, color)) in [
        (-1.6, 1.4, 0x7ee787),
        (17.6, 1.0, 0x79c0ff),
        (-2.8, 0.8, 0xfde047),
        (17.2, 1.6, 0x7ee787),
        (-1.2, 0.8, 0x79c0ff),
        (18.6, 0.8, 0xfde047),
    ]
    .into_iter()
    .enumerate()
    {
        let t = (turn + i as f32 / 6.0).fract();
        let y = 8.0 - t * 8.0;
        let alpha = if t < 0.6 { 1.0 } else { (1.0 - t) / 0.4 };
        rect(x - 0.2, y - 0.2, w + 0.4, 1.0, &rgb(0x171210, alpha * 0.7));
        rect(x, y, w, 0.6, &rgb(color, alpha));
    }
    // Ekranın yüzüne vuran ışığı yazdıkça titrer.
    let glow = if step % 5 < 3 { 0.85 } else { 0.55 };
    rect(3.0, 5.0, 11.0, 0.4, &rgb(0xbfe3ff, glow));
    rect(2.6, 5.4, 11.8, 3.8, &rgb(0x8b95a5, 1.0));
    rect(2.6, 5.4, 11.8, 0.4, &rgb(0xb4bdca, 1.0));
    // Kapaktaki küçük yıldız.
    rect(8.2, 6.4, 0.6, 1.8, body);
    rect(7.6, 7.0, 1.8, 0.6, body);
    rect(1.6, 9.2, 13.8, 0.8, &rgb(0x5f6b7a, 1.0));
    rect(7.0, 9.2, 3.0, 0.3, &rgb(0x465160, 1.0));
}
