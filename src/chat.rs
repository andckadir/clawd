//! Konuşma balonu. Ayrı bir pencere olduğu için açılınca yazmaya hazırdır,
//! başka bir pencereye tıklayınca da klavyeyi bırakır.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::gdk::prelude::GdkCairoContextExt;
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use crate::ai::{self, Event};
use crate::config::{self, Backend};
use crate::crab::Work;
use crate::desktop;
use crate::history;
use crate::i18n::t;
use crate::net;
use crate::recall::Recall;
use crate::screen::desktop_bounds;

const WIDTH: i32 = 400;
const MARGIN: i32 = 8;
/// Yazı kutusu buna kadar uzar, sonrası kutunun içinde kayar.
const INPUT_MAX_HEIGHT: i32 = 120;
/// Araç bu kadar susarsa internete bakılır.
const SILENCE: Duration = Duration::from_secs(12);
const TAIL_W: i32 = 20;
const TAIL_H: i32 = 12;

pub enum Signal {
    Opened,
    Closed,
    Started,
    /// Yanıt sürerken ne yapıldığı değişti.
    Working(Work),
    /// İnternet koptu, gelince yanıt kendiliğinden sürer.
    Offline,
    /// Yanıt bitti (hata dahil). Kullanıcı durdurduysa `Stopped` gelir.
    Finished { is_error: bool },
    Stopped,
}

/// Sürdürülebilen sohbet. Yalnızca başladığı araçta, klasörde ve kayıt ayarında geçerlidir.
struct Session {
    backend: Backend,
    directory: PathBuf,
    saved: bool,
    /// Son soruda verilen talimat.
    persona: String,
    id: String,
}

pub struct Chat {
    window: gtk4::Window,
    root: gtk4::Box,
    log: gtk4::Box,
    scroll: gtk4::ScrolledWindow,
    input: gtk4::TextView,
    input_scroll: gtk4::ScrolledWindow,
    placeholder: gtk4::Label,
    /// Ölü tuş ya da giriş yöntemiyle yazılmakta olan, henüz kutuya girmemiş harf var.
    composing: Cell<bool>,
    button: gtk4::Button,
    status: gtk4::Label,
    /// Ayar dosyasındaki hata. Geçmişin parçası değildir, dosya düzelince kalkar.
    config_error: gtk4::Label,
    tail: gtk4::DrawingArea,
    tail_x: Cell<i32>,
    recall: RefCell<Recall>,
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
        let config_error = label("", "error");
        config_error.set_visible(false);
        // Tek satırlık kutu uzun yazıyı yana kaydırır, bu alt satıra geçirir.
        let input = gtk4::TextView::builder()
            .wrap_mode(gtk4::WrapMode::WordChar)
            .accepts_tab(false)
            .build();
        // Görünür kaydırma çubuğu kutuyu tek satırdan yüksek tutardı.
        let input_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::External)
            .propagate_natural_height(true)
            .max_content_height(INPUT_MAX_HEIGHT)
            .hexpand(true)
            .css_classes(["input"])
            .child(&input)
            .build();
        let placeholder = gtk4::Label::builder()
            .css_classes(["placeholder"])
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .can_target(false)
            .build();
        let input_box = gtk4::Overlay::builder().child(&input_scroll).build();
        input_box.add_overlay(&placeholder);
        let button = gtk4::Button::builder().valign(gtk4::Align::End).build();
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        row.append(&input_box);
        row.append(&button);

        let bubble = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        bubble.add_css_class("bubble");
        bubble.set_size_request(WIDTH, -1);
        bubble.append(&scroll);
        bubble.append(&config_error);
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
            input,
            input_scroll,
            placeholder,
            composing: Cell::new(false),
            button,
            status,
            config_error,
            tail,
            tail_x: Cell::new(WIDTH / 2),
            recall: RefCell::default(),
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
        self.input.buffer().connect_changed({
            let weak = weak.clone();
            move |_| {
                if let Some(c) = weak.upgrade() {
                    c.show_placeholder();
                    c.fit();
                }
            }
        });
        self.input.connect_preedit_changed({
            let weak = weak.clone();
            move |_, preedit| {
                if let Some(c) = weak.upgrade() {
                    c.composing.set(!preedit.is_empty());
                    c.show_placeholder();
                }
            }
        });
        // Satır sayısı yazıdan sonra, yerleşim sırasında belli olur.
        self.input_scroll.vadjustment().connect_changed({
            let weak = weak.clone();
            move |_| {
                if let Some(c) = weak.upgrade() {
                    c.fit();
                }
            }
        });
        self.window.connect_realize({
            let weak = weak.clone();
            move |window| {
                let weak = weak.clone();
                window.surface().unwrap().connect_layout(move |_, _, _| {
                    let weak = weak.clone();
                    glib::idle_add_local_once(move || {
                        if let Some(c) = weak.upgrade() {
                            c.settle_input();
                        }
                    });
                });
            }
        });
        self.button.connect_clicked({
            let weak = weak.clone();
            move |_| {
                let Some(c) = weak.upgrade() else { return };
                if c.is_running() { c.stop() } else { c.submit() }
                c.input.grab_focus();
            }
        });
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        keys.connect_key_pressed({
            let weak = weak.clone();
            move |_, key, _, modifiers| match weak.upgrade() {
                Some(c) if c.on_key(key, modifiers) => glib::Propagation::Stop,
                _ => glib::Propagation::Proceed,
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

    /// Tuşu kendisi kullandıysa `true` döner, yoksa tuş yazı kutusuna gider.
    fn on_key(self: &Rc<Self>, key: gdk::Key, modifiers: gdk::ModifierType) -> bool {
        use gdk::ModifierType as M;
        let shift = modifiers.contains(M::SHIFT_MASK);
        let ctrl = modifiers.contains(M::CONTROL_MASK);
        if modifiers.contains(M::ALT_MASK) {
            return false;
        }
        match key.to_lower() {
            gdk::Key::Escape => self.close(),
            // `Shift+Enter` kutuya kalır, yeni satır açar.
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter
                if !shift && !self.composing.get() && self.input.has_focus() =>
            {
                self.submit()
            }
            // Çok satırlı yazıda oklar önce satırlar arasında gezer.
            gdk::Key::Up | gdk::Key::KP_Up
                if !ctrl && !shift && self.cursor_is_on_line_of(&self.input.buffer().start_iter()) =>
            {
                let current = self.text();
                if let Some(question) = self.recall.borrow_mut().older(&current) {
                    self.fill(question);
                }
            }
            gdk::Key::Down | gdk::Key::KP_Down
                if !ctrl && !shift && self.cursor_is_on_line_of(&self.input.buffer().end_iter()) =>
            {
                if let Some(question) = self.recall.borrow_mut().newer() {
                    self.fill(question);
                }
            }
            gdk::Key::Page_Up | gdk::Key::KP_Page_Up => self.scroll_page(-1.0),
            gdk::Key::Page_Down | gdk::Key::KP_Page_Down => self.scroll_page(1.0),
            gdk::Key::c | gdk::Key::Insert if ctrl => return self.copy(),
            // Terminal alışkanlığı; `Ctrl+V` ve `Shift+Insert` kutunun kendisinde var.
            gdk::Key::v if ctrl && shift => {
                self.input.grab_focus();
                let _ = self.input.activate_action("clipboard.paste", None);
            }
            _ => return false,
        }
        true
    }

    fn fill(&self, text: &str) {
        let buffer = self.input.buffer();
        buffer.set_text(text);
        buffer.place_cursor(&buffer.end_iter());
        self.input.scroll_mark_onscreen(&buffer.get_insert());
    }

    fn text(&self) -> String {
        let buffer = self.input.buffer();
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).into()
    }

    /// İmleç, verilen yerle ekranda aynı satırda mı? Kaydırılan satırlar ayrı sayılır.
    fn cursor_is_on_line_of(&self, place: &gtk4::TextIter) -> bool {
        let buffer = self.input.buffer();
        let cursor = buffer.iter_at_mark(&buffer.get_insert());
        self.input.iter_location(&cursor).y() == self.input.iter_location(place).y()
    }

    /// Pencere büyürken kutu imlece doğru kayıyorsa GTK yeni yüksekliği kaydırmaya yansıtmaz:
    /// ilk satırlar yukarıda kalır, altta boşluk olur. Pencere boyutlanınca burada eşitlenir.
    fn settle_input(&self) {
        let a = self.input_scroll.vadjustment();
        let page = self.input.height() as f64;
        if page > 0.0 && a.page_size() != page {
            let upper = a.upper().max(page);
            let value = a.value().min(upper - page);
            a.configure(value, 0.0, upper, a.step_increment(), a.page_increment(), page);
            self.input.scroll_mark_onscreen(&self.input.buffer().get_insert());
        }
    }

    fn show_placeholder(&self) {
        let is_empty = self.input.buffer().char_count() == 0 && !self.composing.get();
        self.placeholder.set_visible(is_empty);
    }

    fn scroll_page(&self, direction: f64) {
        let a = self.scroll.vadjustment();
        a.set_value(a.value() + direction * a.page_size() * 0.8);
    }

    /// Kutuda seçili yazı varsa onu kutu kopyalar. Yoksa balonda fareyle seçilen, o da yoksa
    /// son yanıt kopyalanır.
    fn copy(self: &Rc<Self>) -> bool {
        if self.input.buffer().has_selection() {
            return false;
        }
        let messages: Vec<gtk4::Label> = std::iter::successors(self.log.first_child(), |w| {
            w.next_sibling()
        })
        .filter_map(|w| w.downcast().ok())
        .collect();
        let selected = messages.iter().chain([&self.config_error]).find_map(|l| {
            let (start, end) = l.selection_bounds()?;
            let (start, end) = (start.min(end) as usize, start.max(end) as usize);
            Some(l.text().chars().skip(start).take(end - start).collect::<String>())
        });
        // İlk satır karşılamadır, yanıt sayılmaz.
        let answer = || {
            let last = messages.iter().skip(1).rfind(|l| l.has_css_class("answer"))?;
            Some(last.text().to_string())
        };
        let Some(text) = selected.or_else(answer) else { return true };
        self.window.clipboard().set_text(&text);
        if !self.is_running() {
            self.set_status(Some(t().copied));
            let chat = self.clone();
            glib::timeout_add_local_once(Duration::from_millis(1500), move || {
                if !chat.is_running() {
                    chat.set_status(None);
                }
            });
        }
        true
    }

    fn greet(&self) {
        self.add(t().greeting, "answer");
    }

    /// Dil, renk ve araç ayarlarını arayüze yansıtır.
    pub fn apply_config(&self) {
        self.placeholder.set_text(t().placeholder(config::get().ai.backend));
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

    /// Ayar hatasını gösterir, `None` kaldırır. Önceden bir hata duruyorsa `true` döner.
    pub fn set_config_error(&self, text: Option<&str>) -> bool {
        let had_error = self.config_error.get_visible();
        self.config_error.set_text(text.unwrap_or_default());
        self.config_error.set_visible(text.is_some());
        self.fit();
        had_error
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
        self.input.grab_focus();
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
        let was_running = self.is_running();
        self.stop();
        self.session.replace(None);
        // Süren yanıt varsa kayıt süreç kapanınca silinir.
        if !was_running {
            self.discard_ended();
        }
        while let Some(child) = self.log.first_child() {
            self.log.remove(&child);
        }
        self.set_status(None);
        self.greet();
    }

    /// Kaydedilmesi istenmeyen ve bitmiş sohbetleri siler.
    fn discard_ended(&self) {
        history::discard(self.session.borrow().as_ref().map(|s| s.id.as_str()));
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
        let prompt = self.text().trim().to_owned();
        if prompt.is_empty() || self.is_running() {
            return;
        }
        self.fill("");
        self.recall.borrow_mut().push(&prompt);
        self.add(&format!("› {prompt}"), "user");
        glib::spawn_future_local(self.clone().converse(prompt));
    }

    /// Soruyu sorar ve yanıtı balona yazar. İnternet koparsa bekler, gelince sürdürür.
    async fn converse(self: Rc<Self>, prompt: String) {
        let settings = config::get();
        let ai = &settings.ai;
        let generation = self.generation.get();
        let persona = ai::persona(ai);
        let (mut session, is_changed) = self
            .session
            .borrow()
            .as_ref()
            .filter(|s| {
                s.backend == ai.backend && s.directory == ai.directory && s.saved == ai.history
            })
            .map_or((None, false), |s| (Some(s.id.clone()), s.persona != persona));
        let mut message =
            if is_changed { ai::with_new_settings(ai, &prompt) } else { prompt.clone() };
        let mut reply = Reply::default();
        // Bir araç çalıştıysa soru baştan sorulmaz, iş iki kez yapılmasın.
        let mut has_worked = false;
        let mut is_error = false;

        (self.notify)(Signal::Started);
        loop {
            let question = match ai::ask(ai, session.as_deref(), &message) {
                Ok(q) => q,
                Err(e) => {
                    self.add(&t().cannot_start.replace("{}", e.message()), "error");
                    is_error = true;
                    break;
                }
            };
            let proc = question.process.clone();
            self.running.replace(Some(proc.clone()));
            self.button.set_label(t().stop);
            self.set_status(Some(t().thinking));
            let link = Rc::new(Link::default());
            glib::spawn_future_local(self.clone().watch(proc.clone(), link.clone(), ai.backend));

            let current = || {
                self.generation.get() == generation && self.running.borrow().as_ref() == Some(&proc)
            };
            let result = question
                .run(|event| {
                    link.heard(&event);
                    // Oturum kimliği durdurulsa da saklanır ki sohbet kaldığı yerden sürsün.
                    if let Event::Session(id) = &event {
                        if !ai.history {
                            history::mark_unsaved(ai.backend, id);
                        }
                        if self.generation.get() == generation {
                            self.session.replace(Some(Session {
                                backend: ai.backend,
                                directory: ai.directory.clone(),
                                saved: ai.history,
                                persona: persona.clone(),
                                id: id.clone(),
                            }));
                        }
                        return;
                    }
                    // Bağlantı koptuğu için kapatılan aracın son sözleri gösterilmez.
                    if !current() || link.is_lost.get() {
                        return;
                    }
                    match event {
                        Event::Session(_) | Event::ToolDone | Event::Stalled => {}
                        Event::TextStart => {
                            (self.notify)(Signal::Working(Work::Think));
                            reply.start_block();
                        }
                        Event::Text(t) => {
                            self.set_status(None);
                            reply.push(&self, &t);
                        }
                        Event::Tool(name) => {
                            has_worked = true;
                            reply.end_block();
                            (self.notify)(Signal::Working(ai::work(&name)));
                            self.set_status(Some(&t().using_tool.replace("{}", &name)));
                        }
                        Event::Done { text: full, is_error: e } => {
                            is_error = e;
                            if e || reply.text.is_empty() {
                                self.add(&full, if e { "error" } else { "answer" });
                            }
                        }
                    }
                })
                .await;
            if !current() {
                self.discard_ended();
                return;
            }
            if !link.is_lost.get() {
                self.discard_ended();
                if let Err(msg) = result {
                    is_error = true;
                    self.add(&msg, "error");
                }
                break;
            }

            reply.drop_unfinished(&self);
            if has_worked {
                session = self.session.borrow().as_ref().map(|s| s.id.clone());
                message = ai::CONTINUE.to_owned();
            } else if session.is_none()
                && let Some(s) = self.session.take()
            {
                // Soru yeni bir sohbette baştan sorulacak, yarım kalan geçmişte durmasın.
                history::mark_unsaved(s.backend, &s.id);
            }
            self.discard_ended();
            self.set_status(Some(t().offline));
            (self.notify)(Signal::Offline);
            let mut pause = 2;
            while !net::reachable(ai.backend).await {
                glib::timeout_future_seconds(pause).await;
                pause = (pause + 1).min(8);
                if !current() {
                    return;
                }
            }
            if !current() {
                return;
            }
            (self.notify)(Signal::Working(Work::Think));
        }
        self.running.replace(None);
        self.button.set_label(t().ask);
        self.set_status(None);
        (self.notify)(Signal::Finished { is_error });
    }

    /// Yanıt beklenirken bağlantıyı izler, koptuysa süreci kapatır. Araçlar kendileri dakikalarca
    /// sessizce yeniden dener.
    async fn watch(self: Rc<Self>, proc: gio::Subprocess, link: Rc<Link>, backend: Backend) {
        let is_over = || self.running.borrow().as_ref() != Some(&proc);
        // Sunucuya buradan hiç ulaşılamıyorsa (vekil sunucu gibi) sessizlik bir şey anlatmaz.
        let was_reachable = net::reachable(backend).await;
        loop {
            glib::timeout_future_seconds(1).await;
            if is_over() {
                return;
            }
            let is_suspect = || {
                // Bilgisayarda süren bir iş internet olmasa da yarıda kesilmez.
                link.working.get() == 0
                    && (link.is_stalled.get()
                        || net::is_unplugged()
                        || (was_reachable && link.heard_at.get().elapsed() > SILENCE))
            };
            if !is_suspect() {
                continue;
            }
            if net::reachable(backend).await {
                link.is_stalled.set(false);
                link.heard_at.set(Instant::now());
                continue;
            }
            // Anlık bir kesinti olabilir, bir kez daha bakılır.
            glib::timeout_future_seconds(2).await;
            if net::reachable(backend).await || !is_suspect() {
                continue;
            }
            if is_over() {
                return;
            }
            link.is_lost.set(true);
            proc.send_signal(15);
            glib::timeout_future_seconds(3).await;
            proc.force_exit();
            return;
        }
    }
}

/// Balondaki yanıt. Araç kullanımlarının arasındaki her metin ayrı bir bölümdür.
#[derive(Default)]
struct Reply {
    label: Option<gtk4::Label>,
    text: String,
    /// Yazılmakta olan bölümün başladığı yer.
    open: Option<usize>,
}

impl Reply {
    fn start_block(&mut self) {
        self.open = Some(self.text.len());
        if !self.text.is_empty() {
            self.text.push_str("\n\n");
        }
    }

    fn end_block(&mut self) {
        self.open = None;
    }

    fn push(&mut self, chat: &Chat, text: &str) {
        self.text.push_str(text);
        self.label.get_or_insert_with(|| chat.add("", "answer")).set_text(self.text.trim());
        chat.fit();
    }

    /// Yarım kalan bölümü siler, çünkü model onu yeniden yazacak.
    fn drop_unfinished(&mut self, chat: &Chat) {
        if let Some(start) = self.open.take() {
            self.text.truncate(start);
        }
        if let Some(l) = &self.label {
            l.set_text(self.text.trim());
        }
        if self.text.trim().is_empty()
            && let Some(l) = self.label.take()
        {
            chat.log.remove(&l);
        }
        chat.fit();
    }
}

/// Çalışan aracın bağlantısı hakkında bilinenler.
struct Link {
    /// Araç son olarak ne zaman bir şey yazdı?
    heard_at: Cell<Instant>,
    /// Sunucuya ulaşamadığını bildirdi.
    is_stalled: Cell<bool>,
    /// Bilgisayarda süren komut ve dosya işleri.
    working: Cell<u32>,
    /// Bağlantı koptu, süreç bu yüzden kapatıldı.
    is_lost: Cell<bool>,
}

impl Default for Link {
    fn default() -> Self {
        Link {
            heard_at: Cell::new(Instant::now()),
            is_stalled: Cell::new(false),
            working: Cell::new(0),
            is_lost: Cell::new(false),
        }
    }
}

impl Link {
    fn heard(&self, event: &Event) {
        self.heard_at.set(Instant::now());
        match event {
            Event::Stalled => {
                self.is_stalled.set(true);
                self.working.set(0);
            }
            Event::Tool(_) => self.working.set(self.working.get() + 1),
            Event::ToolDone => self.working.set(self.working.get().saturating_sub(1)),
            _ => {
                self.is_stalled.set(false);
                self.working.set(0);
            }
        }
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
