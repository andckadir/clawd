//! Yengeci çizen bileşen. Her hücre düz bir dikdörtgendir, resim dosyası yoktur.

use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{gdk, glib, graphene};

use crate::crab::{Emote, Eyes, Pose};

/// Terminaldeki yengeçle aynı oranlar: 17x10 hücre.
pub const COLS: i32 = 17;
pub const ROWS: i32 = 10;
const LEG_COLS: [i32; 4] = [2, 4, 12, 14];

/// Ekranda çizilecek kare: sol üst köşe (piksel), hücre boyu ve duruş.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame {
    pub left: i32,
    pub top: i32,
    pub cell: i32,
    /// Sağ kenara yakın: uyku harfleri taşmasın diye sola doğru çıkar.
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
    let dy = p.drop as f32;

    rect(2.0, dy, 13.0, 8.0, &body);
    rect(0.0, 4.0 + dy - p.arms[0] as f32, 2.0, 2.0, &body);
    rect(15.0, 4.0 + dy - p.arms[1] as f32, 2.0, 2.0, &body);
    for (col, len) in LEG_COLS.into_iter().zip(p.legs) {
        rect(col as f32, 8.0 + dy, 1.0, len as f32, &body);
    }

    for col in [4.0, 12.0] {
        let x = col + p.look as f32;
        match p.eyes {
            Eyes::Open => rect(x, 2.0 + dy, 1.0, 2.0, &eye),
            Eyes::Closed => rect(x - 0.4, 3.4 + dy, 1.8, 0.6, &eye),
            // ^ ^
            Eyes::Happy => {
                rect(x, 2.2 + dy, 1.0, 0.8, &eye);
                rect(x - 0.8, 3.0 + dy, 0.8, 0.8, &eye);
                rect(x + 1.0, 3.0 + dy, 0.8, 0.8, &eye);
            }
        }
    }

    // Açık ve koyu duvar kâğıdında görünsün diye simgelerin koyu bir gölgesi var.
    let icon = |x: f32, y: f32, w: f32, h: f32, color: &gdk::RGBA| {
        rect(x - 0.2, y - 0.2, w + 0.4, h + 0.4, &dark);
        rect(x, y, w, h, color);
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
    }
}
