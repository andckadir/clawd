//! Tek bir ekranı kaplayan şeffaf katman. Her ekranda bir tane vardır; yengeç iki
//! ekranın sınırındayken ikisi de kendi payına düşen parçayı çizer.

use std::cell::RefCell;

use gtk4::prelude::*;
use gtk4::{cairo, gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use crate::stage::{COLS, Frame, ROWS, Stage};

type Rect = (i32, i32, i32, i32);

const TOAST_CHARS: usize = 44;

pub struct Screen {
    pub id: u32,
    pub monitor: gdk::Monitor,
    pub window: gtk4::Window,
    pub stage: Stage,
    pub overlay: gtk4::Overlay,
    toast: gtk4::Label,
    toast_layer: gtk4::Fixed,
    menu: gtk4::PopoverMenu,
    pub geometry_handler: RefCell<Option<glib::SignalHandlerId>>,
    /// Son uygulanan tıklanabilir bölge. `None` ise henüz uygulanmadı.
    region: RefCell<Option<Vec<Rect>>>,
}

impl Screen {
    pub fn new(app: &gtk4::Application, id: u32, monitor: &gdk::Monitor, menu: &gio::Menu) -> Self {
        let window = gtk4::Window::builder()
            .application(app)
            .title("Clawd")
            .css_classes(["clawd"])
            .build();
        window.init_layer_shell();
        window.set_namespace(Some("clawd"));
        window.set_layer(Layer::Top);
        window.set_keyboard_mode(KeyboardMode::None);
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            window.set_anchor(edge, true);
        }
        window.set_monitor(Some(monitor));

        let stage = Stage::new();
        let toast = gtk4::Label::builder()
            .css_classes(["toast"])
            .wrap(true)
            .max_width_chars(TOAST_CHARS as i32)
            .visible(false)
            .build();
        let toast_layer = gtk4::Fixed::new();
        toast_layer.put(&toast, 0.0, 0.0);
        let overlay = gtk4::Overlay::builder().child(&stage).build();
        overlay.add_overlay(&toast_layer);
        window.set_child(Some(&overlay));

        let menu = gtk4::PopoverMenu::from_model(Some(menu));
        menu.set_parent(&overlay);
        menu.set_position(gtk4::PositionType::Top);

        Screen {
            id,
            monitor: monitor.clone(),
            window,
            stage,
            overlay,
            toast,
            toast_layer,
            menu,
            geometry_handler: RefCell::default(),
            region: RefCell::default(),
        }
    }

    /// Katmanın boyutu; pencere henüz yerleşmediyse ekranın boyutu.
    pub fn size(&self) -> (i32, i32) {
        match (self.stage.width(), self.stage.height()) {
            (w, h) if w > 0 && h > 0 => (w, h),
            _ => {
                let g = self.monitor.geometry();
                (g.width(), g.height())
            }
        }
    }

    pub fn name(&self) -> String {
        self.monitor.connector().map(Into::into).unwrap_or_default()
    }

    pub fn set_keyboard(&self, exclusive: bool) {
        self.window.set_keyboard_mode(if exclusive {
            KeyboardMode::Exclusive
        } else {
            KeyboardMode::None
        });
    }

    /// GTK boyut değişince tıklanabilir bölgeyi sıfırlayabilir, yeniden uygulat.
    pub fn forget_region(&self) {
        self.region.replace(None);
    }

    pub fn contains_crab(&self, x: f64, y: f64) -> bool {
        self.stage.frame().is_some_and(|f| {
            let (x, y) = (x as i32 - f.left, y as i32 - f.top);
            (0..COLS * f.cell).contains(&x) && (0..ROWS * f.cell).contains(&y)
        })
    }

    pub fn open_menu(&self) {
        if let Some(f) = self.stage.frame() {
            let (w, h) = (COLS * f.cell, ROWS * f.cell);
            self.menu.set_pointing_to(Some(&gdk::Rectangle::new(f.left, f.top, w, h)));
            self.menu.popup();
        }
    }

    pub fn connect_menu_closed(&self, f: impl Fn() + 'static) {
        self.menu.connect_closed(move |_| f());
    }

    /// Yengeci ve varsa bildirimini gösterir, tıklanabilir bölgeyi günceller.
    pub fn show(&self, frame: Option<Frame>, toast: Option<&str>) {
        let (w, h) = self.size();
        // Simgeler gövdeden taşabildiği için biraz dışarıdayken de çizilir.
        let frame = frame.filter(|f| {
            let margin = 24 * f.cell;
            f.left + COLS * f.cell + margin > 0 && f.left - margin < w
        });
        self.stage.show_frame(frame);

        let mut rects = vec![];
        if let Some(f) = frame {
            rects.extend(clip((f.left, f.top, COLS * f.cell, ROWS * f.cell), w, h));
        }
        let toast = toast.zip(frame);
        self.toast.set_visible(toast.is_some());
        if let Some((text, f)) = toast {
            // Fixed en küçük boyutu verir, uzun metin sütun gibi daralmasın.
            self.toast.set_width_chars(text.chars().count().min(TOAST_CHARS) as i32);
            self.toast.set_text(text);
            let (_, size) = self.toast.preferred_size();
            let x = f.left + (COLS * f.cell - size.width()) / 2;
            let x = x.clamp(8, (w - size.width() - 8).max(8));
            let y = (f.top - size.height() - f.cell * 2).max(0);
            self.toast_layer.move_(&self.toast, x as f64, y as f64);
            rects.push((x, y, size.width(), size.height()));
        }

        // Yalnızca yengeç (ve bildirimi) tıklanır, gerisi alttaki pencerelere geçer.
        if self.region.borrow().as_ref() != Some(&rects)
            && let Some(surface) = self.window.surface()
        {
            let region = cairo::Region::create();
            for &(x, y, w, h) in &rects {
                let _ = region.union_rectangle(&cairo::RectangleInt::new(x, y, w, h));
            }
            surface.set_input_region(Some(&region));
            self.stage.queue_draw();
            self.region.replace(Some(rects));
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        if let Some(id) = self.geometry_handler.take() {
            self.monitor.disconnect(id);
        }
        self.menu.unparent();
        self.window.destroy();
    }
}

fn clip((x, y, rw, rh): Rect, w: i32, h: i32) -> Option<Rect> {
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + rw).min(w), (y + rh).min(h));
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1 - x0, y1 - y0))
}

/// Bağlı ekranlar, soldan sağa (üst üsteyse yukarıdan aşağıya).
pub fn monitors() -> Vec<gdk::Monitor> {
    let Some(display) = gdk::Display::default() else { return vec![] };
    let mut all: Vec<_> = display
        .monitors()
        .iter::<gdk::Monitor>()
        .flatten()
        .filter(|m| m.is_valid() && m.geometry().width() > 0)
        .collect();
    all.sort_by_key(|m| (m.geometry().x(), m.geometry().y()));
    all
}

/// Bütün ekranları kapsayan dikdörtgen (x, y, en, boy).
pub fn desktop_bounds() -> Rect {
    let all = monitors().into_iter().map(|m| m.geometry()).reduce(|a, b| a.union(&b));
    all.map_or((0, 0, 0, 0), |g| (g.x(), g.y(), g.width(), g.height()))
}

/// Masaüstündeki bir noktanın hangi ekranda olduğunu bulur (boşluktaysa en yakını).
/// Ekranın sırasını, o ekrandaki `x`'i ve ekranın tabanından yüksekliği döndürür.
pub fn locate_point(screens: &[Rect], gx: f64, gy: f64) -> Option<(usize, f64, f64)> {
    let gap = |v: f64, start: i32, len: i32| {
        (start as f64 - v).max(v - (start + len) as f64).max(0.0)
    };
    let (i, &(x, y, w, h)) = screens.iter().enumerate().min_by(|(_, a), (_, b)| {
        let d = |r: &Rect| gap(gx, r.0, r.2).hypot(gap(gy, r.1, r.3));
        d(a).total_cmp(&d(b))
    })?;
    Some((i, (gx - x as f64).clamp(0.0, w as f64), (y + h) as f64 - gy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_screen_under_the_pointer() {
        let side = [(0, 0, 1920, 1080), (1920, 0, 1706, 1066)];
        assert_eq!(locate_point(&side, 100.0, 1000.0), Some((0, 100.0, 80.0)));
        assert_eq!(locate_point(&side, 2020.0, 1000.0), Some((1, 100.0, 66.0)));
        assert_eq!(locate_point(&side, 9000.0, 500.0), Some((1, 1706.0, 566.0)));
        let stacked = [(0, 0, 1920, 1080), (0, 1080, 1920, 1080)];
        assert_eq!(locate_point(&stacked, 50.0, 2000.0), Some((1, 50.0, 160.0)));
        assert_eq!(locate_point(&[], 0.0, 0.0), None);
    }

    #[test]
    fn clips_to_the_screen() {
        assert_eq!(clip((-40, 10, 85, 50), 100, 100), Some((0, 10, 45, 50)));
        assert_eq!(clip((60, 10, 85, 50), 100, 100), Some((60, 10, 40, 50)));
        assert_eq!(clip((120, 10, 85, 50), 100, 100), None);
    }
}
