//! Konuşma balonu. Ayrı bir pencere olduğu için açılınca yazmaya hazırdır,
//! başka bir pencereye tıklayınca da klavyeyi bırakır.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk4::gdk::prelude::GdkCairoContextExt;
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use crate::ai::{self, Event};
use crate::config::{self, Backend};
use crate::desktop;
use crate::i18n::t;
use crate::screen::desktop_bounds;

const WIDTH: i32 = 400;
const MARGIN: i32 = 8;
const TAIL_W: i32 = 20;
const TAIL_H: i32 = 12;

pub enum Signal {
    Opened,
    Closed,
    Started,
    /// Yanıt bitti (hata dahil). Kullanıcı durdurduysa `Stopped` gelir.
    Finished { is_error: bool },
    Stopped,
}

/// Sürdürülebilen sohbet. Yalnızca başladığı araçta ve klasörde geçerlidir.
struct Session {
    backend: Backend,
    directory: PathBuf,
    id: String,
}

pub struct Chat {
    window: gtk4::Window,
    root: gtk4::Box,
    log: gtk4::Box,
    scroll: gtk4::ScrolledWindow,
    entry: gtk4::Entry,
    button: gtk4::Button,
    status: gtk4::Label,
    tail: gtk4::DrawingArea,
    tail_x: Cell<i32>,
    session: RefCell<Option<Session>>,
    running: RefCell<Option<gio::Subprocess>>,
    /// "Yeni sohbet" sonrası eski yanıtın balona yazmasını önler.
    generation: Cell<u32>,
    monitor: RefCell<Option<gdk::Monitor>>,
    /// Farenin az önce gönderildiği nokta (masaüstü üzerinde).
    aimed: Cell<Option<(f64, f64)>>,
    notify: Box<dyn Fn(Signal)>,
}

impl Chat {
    pub fn new(
        app: &gtk4::Application,
        notify: impl Fn(Signal) + 'static,
    ) -> Rc<Self> {
        let window = gtk4::Window::builder()
            .application(app)
            .title("Clawd")
            .default_width(WIDTH)
            .css_classes(["clawd"])
            .build();
        window.init_layer_shell();
        window.set_namespace(Some("clawd-chat"));
        window.set_layer(Layer::Top);
        window.set_keyboard_mode(KeyboardMode::OnDemand);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Bottom, true);

        let log = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(360)
            .child(&log)
            .build();
        let status = label("", "status");
        status.set_visible(false);
        let entry = gtk4::Entry::builder()
            .hexpand(true)
            .build();
        let button = gtk4::Button::new();
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        row.append(&entry);
        row.append(&button);

        let bubble = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        bubble.add_css_class("bubble");
        bubble.set_size_request(WIDTH, -1);
        bubble.append(&scroll);
        bubble.append(&status);
        bubble.append(&row);

        let tail = gtk4::DrawingArea::builder().content_height(TAIL_H).build();
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        root.set_valign(gtk4::Align::End);
        root.append(&bubble);
        root.append(&tail);
        window.set_child(Some(&root));

        let chat = Rc::new(Chat {
            window,
            root,
            log,
            scroll,
            entry,
            button,
            status,
            tail,
            tail_x: Cell::new(WIDTH / 2),
            session: RefCell::default(),
            running: RefCell::default(),
            generation: Cell::new(0),
            monitor: RefCell::default(),
            aimed: Cell::new(None),
            notify: Box::new(notify),
        });
        chat.apply_config();
        chat.greet();
        chat.connect();
        chat
    }

    fn connect(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.entry.connect_activate({
            let weak = weak.clone();
            move |_| {
                if let Some(c) = weak.upgrade() {
                    c.submit();
                }
            }
        });
        self.button.connect_clicked({
            let weak = weak.clone();
            move |_| {
                let Some(c) = weak.upgrade() else { return };
                if c.is_running() { c.stop() } else { c.submit() }
                c.entry.grab_focus();
            }
        });
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        keys.connect_key_pressed({
            let weak = weak.clone();
            move |_, key, _, _| {
                if key == gdk::Key::Escape && let Some(c) = weak.upgrade() {
                    c.close();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            }
        });
        self.window.add_controller(keys);
        let motion = gtk4::EventControllerMotion::new();
        motion.connect_enter({
            let weak = weak.clone();
            move |_, x, y| {
                if let Some(c) = weak.upgrade() {
                    c.correct_aim(x, y);
                }
            }
        });
        motion.connect_motion({
            let weak = weak.clone();
            move |_, x, y| {
                if let Some(c) = weak.upgrade() {
                    c.correct_aim(x, y);
                }
            }
        });
        self.window.add_controller(motion);
        self.window.connect_close_request({
            let weak = weak.clone();
            move |_| {
                if let Some(c) = weak.upgrade() {
                    c.close();
                }
                glib::Propagation::Stop
            }
        });
        self.tail.set_draw_func({
            let weak = weak.clone();
            move |_, cr, _, _| {
                let Some(c) = weak.upgrade() else { return };
                draw_tail(cr, c.tail_x.get());
            }
        });
        // İçerik uzadıkça en alta kaydır. Bu sinyal yerleşim sırasında gelir, o an
        // verilen değer çizime yansımaz; bu yüzden bir sonraki boş ana ertelenir.
        self.scroll.vadjustment().connect_changed(|a| {
            let a = a.clone();
            glib::idle_add_local_once(move || a.set_value(a.upper()));
        });
    }

    fn greet(&self) {
        self.add(t().greeting, "answer");
    }

    /// Dil, renk ve araç ayarlarını arayüze yansıtır.
    pub fn apply_config(&self) {
        self.entry.set_placeholder_text(Some(t().placeholder(config::get().ai.backend)));
        self.button.set_label(if self.is_running() { t().stop } else { t().ask });
        self.tail.queue_draw();
        // Henüz bir şey konuşulmadıysa karşılama da yeni dilde olsun.
        if self.log.first_child().is_some() && self.log.first_child() == self.log.last_child() {
            self.reset();
        }
    }

    fn add(&self, text: &str, class: &str) -> gtk4::Label {
        let l = label(text, class);
        self.log.append(&l);
        self.fit();
        l
    }

    /// Pencereyi içeriğe göre büyütür veya küçültür; GTK bunu kendiliğinden yapmaz.
    fn fit(&self) {
        let (window, root) = (self.window.clone(), self.root.clone());
        glib::idle_add_local_once(move || {
            let (_, height, _, _) = root.measure(gtk4::Orientation::Vertical, WIDTH);
            window.set_default_size(WIDTH, height);
        });
    }

    pub fn show_error(&self, text: &str) {
        self.add(text, "error");
    }

    pub fn is_open(&self) -> bool {
        self.window.is_visible()
    }

    pub fn is_running(&self) -> bool {
        self.running.borrow().is_some()
    }

    pub fn open(self: &Rc<Self>, monitor: &gdk::Monitor) {
        if !self.is_open() {
            if let Some(name) = monitor.connector() {
                desktop::activate_monitor(&name);
            }
            self.window.set_monitor(Some(monitor));
            self.monitor.replace(Some(monitor.clone()));
            self.window.present();
            (self.notify)(Signal::Opened);
            // Balon boyutunu ve yerini alsın, sonra fare düğmenin üstüne gelsin.
            if config::get().behavior.move_pointer {
                let chat = self.clone();
                glib::timeout_add_local_once(Duration::from_millis(80), move || chat.aim());
            }
        }
        self.entry.grab_focus();
    }

    /// Fareyi düğmenin üstüne taşımaya başlar. Pencere ekrandaki yerini bilemediği için
    /// (paneller onu kaydırabilir) fare önce balonun ortasına gider. Balon farenin
    /// nereye geldiğini görünce `correct_aim` kalan farkı kapatır.
    fn aim(self: &Rc<Self>) {
        if !self.is_open() {
            return;
        }
        let Some(g) = self.monitor.borrow().as_ref().map(|m| m.geometry()) else { return };
        let x = g.x() + self.window.margin(Edge::Left) + WIDTH / 2;
        let bottom = g.y() + g.height() - self.window.margin(Edge::Bottom);
        let at = (x as f64, (bottom - self.window.height() / 2) as f64);
        self.aimed.set(Some(at));
        // Balon önceki sefer fare üstündeyken kapandıysa GTK yeniden girişi bildirmez, ama
        // hareketi bildirir: bu yüzden bir piksel yandan gelinir. Masaüstü desteklemiyorsa
        // fare olduğu yerde kalır.
        let _ = desktop::move_pointer((at.0 - 1.0, at.1), desktop_bounds());
        let _ = desktop::move_pointer(at, desktop_bounds());
        // Fare balona ulaşmadıysa sonradan gelen gerçek hareketi düzeltme sanma.
        let chat = self.clone();
        glib::timeout_add_local_once(Duration::from_millis(200), move || chat.aimed.set(None));
    }

    fn correct_aim(&self, x: f64, y: f64) {
        let Some((sent_x, sent_y)) = self.aimed.take() else { return };
        let (w, h) = (self.button.width() as f32, self.button.height() as f32);
        let middle = gtk4::graphene::Point::new(w / 2.0, h / 2.0);
        if let Some(p) = self.button.compute_point(&self.window, &middle) {
            let at = (sent_x + p.x() as f64 - x, sent_y + p.y() as f64 - y);
            let _ = desktop::move_pointer(at, desktop_bounds());
        }
    }

    pub fn close(&self) {
        if self.is_open() {
            self.window.set_visible(false);
            (self.notify)(Signal::Closed);
        }
    }

    /// Balonu yengecin üstüne yerleştirir. `above` yengecin tepesinin yerden yüksekliğidir.
    pub fn place(&self, monitor: &gdk::Monitor, crab_x: i32, above: i32, size: (i32, i32)) {
        let (world_w, world_h) = size;
        // Yengeç öbür ekrana taşındıysa balon da peşinden gider.
        if self.monitor.borrow().as_ref() != Some(monitor) {
            self.monitor.replace(Some(monitor.clone()));
            self.window.set_monitor(Some(monitor));
        }
        let left = (crab_x - WIDTH / 2).clamp(MARGIN, (world_w - WIDTH - MARGIN).max(MARGIN));
        let height = self.window.height().max(120);
        let bottom = (above + 4).min(world_h - height - MARGIN).max(0);
        if self.window.margin(Edge::Left) != left {
            self.window.set_margin(Edge::Left, left);
        }
        if self.window.margin(Edge::Bottom) != bottom {
            self.window.set_margin(Edge::Bottom, bottom);
        }
        let tail = (crab_x - left).clamp(TAIL_W, WIDTH - TAIL_W);
        if self.tail_x.replace(tail) != tail {
            self.tail.queue_draw();
        }
    }

    pub fn reset(&self) {
        self.generation.set(self.generation.get() + 1);
        if self.is_running() {
            self.stop();
        }
        self.session.replace(None);
        while let Some(child) = self.log.first_child() {
            self.log.remove(&child);
        }
        self.set_status(None);
        self.greet();
    }

    pub fn stop(&self) {
        if let Some(p) = self.running.take() {
            p.send_signal(15);
            self.button.set_label(t().ask);
            self.set_status(None);
            (self.notify)(Signal::Stopped);
        }
    }

    fn set_status(&self, text: Option<&str>) {
        self.status.set_text(text.unwrap_or_default());
        self.status.set_visible(text.is_some());
        self.fit();
    }

    fn submit(self: &Rc<Self>) {
        let prompt = self.entry.text().trim().to_owned();
        if prompt.is_empty() || self.is_running() {
            return;
        }
        self.entry.set_text("");
        self.add(&format!("› {prompt}"), "user");
        let settings = config::get();
        let session = self
            .session
            .borrow()
            .as_ref()
            .filter(|s| s.backend == settings.ai.backend && s.directory == settings.ai.directory)
            .map(|s| s.id.clone());
        let question = match ai::ask(&settings.ai, session.as_deref(), &prompt) {
            Ok(q) => q,
            Err(e) => {
                self.add(&t().cannot_start.replace("{}", e.message()), "error");
                (self.notify)(Signal::Finished { is_error: true });
                return;
            }
        };
        let proc = question.process.clone();
        self.running.replace(Some(proc.clone()));
        self.button.set_label(t().stop);
        self.set_status(Some(t().thinking));
        (self.notify)(Signal::Started);

        let chat = self.clone();
        let generation = self.generation.get();
        glib::spawn_future_local(async move {
            let mut answer: Option<gtk4::Label> = None;
            let mut text = String::new();
            let mut is_error = false;
            let current = || {
                chat.generation.get() == generation
                    && chat.running.borrow().as_ref() == Some(&proc)
            };
            let result = question.run(|event| {
                // Oturum kimliği durdurulsa da saklanır ki sohbet kaldığı yerden sürsün.
                if let Event::Session(id) = &event {
                    if chat.generation.get() == generation {
                        chat.session.replace(Some(Session {
                            backend: settings.ai.backend,
                            directory: settings.ai.directory.clone(),
                            id: id.clone(),
                        }));
                    }
                    return;
                }
                if !current() {
                    return;
                }
                match event {
                    Event::Session(_) => {}
                    Event::TextStart => {
                        if !text.is_empty() {
                            text.push_str("\n\n");
                        }
                    }
                    Event::Text(t) => {
                        text.push_str(&t);
                        chat.set_status(None);
                        answer
                            .get_or_insert_with(|| chat.add("", "answer"))
                            .set_text(text.trim());
                        chat.fit();
                    }
                    Event::Tool(name) => chat.set_status(Some(&t().using_tool.replace("{}", &name))),
                    Event::Done { text: full, is_error: e } => {
                        is_error = e;
                        if e || text.is_empty() {
                            chat.add(&full, if e { "error" } else { "answer" });
                        }
                    }
                }
            })
            .await;
            if !current() {
                return;
            }
            if let Err(msg) = result {
                is_error = true;
                chat.add(&msg, "error");
            }
            chat.running.replace(None);
            chat.button.set_label(t().ask);
            chat.set_status(None);
            (chat.notify)(Signal::Finished { is_error });
        });
    }
}

fn label(text: &str, class: &str) -> gtk4::Label {
    gtk4::Label::builder()
        .label(text)
        .css_classes([class])
        .wrap(true)
        .wrap_mode(gtk4::pango::WrapMode::WordChar)
        .xalign(0.0)
        .selectable(class != "status")
        .focusable(false)
        .build()
}

/// Piksel basamaklı balon kuyruğu, çerçeveyle birleşir.
fn draw_tail(cr: &gtk4::cairo::Context, x: i32) {
    let half = TAIL_W / 2;
    let steps = 5;
    let color = config::get().look.color;
    let step_h = TAIL_H as f64 / steps as f64;
    for i in 0..steps {
        let w = (half - i * 2) as f64;
        let y = i as f64 * step_h;
        cr.set_source_color(&color);
        cr.rectangle(x as f64 - w, y, w * 2.0, step_h + 0.5);
        let _ = cr.fill();
    }
}
