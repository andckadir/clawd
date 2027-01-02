mod ai;
mod anim;
mod chat;
mod config;
mod crab;
mod desktop;
mod history;
mod i18n;
mod net;
mod recall;
mod screen;
mod stage;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use gtk4_layer_shell::{Layer, LayerShell};

use anim::Trick;
use chat::{Chat, Signal};
use config::Overrides;
use crab::{Crab, Habits};
use i18n::t;
use screen::{Screen, locate_point, monitors};
use stage::{COLS, Frame, ROWS};

const APP_ID: &str = "dev.clawd.Clawd";
const DRAG_THRESHOLD: f64 = 6.0;
const DOUBLE_CLICK: Duration = Duration::from_millis(260);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Command {
    Start,
    Chat,
    Control,
    Sleep,
    /// Ad verilmediyse rastgele bir numara.
    Trick(Option<Trick>),
    Settings,
    Quit,
}

#[derive(Clone, Debug)]
struct Options {
    command: Command,
    overrides: Overrides,
}

/// Yardım istendiyse `None` döner.
fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Option<Options>, String> {
    let mut o = Options { command: Command::Start, overrides: Overrides::default() };
    let mut args = args.into_iter().peekable();
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} ?"));
        match a.as_str() {
            "-h" | "--help" => return Ok(None),
            "--output" => o.overrides.start_screen = Some(value()?),
            "--size" => {
                let size = value()?.parse().ok().filter(|n| (2..=20).contains(n));
                o.overrides.size = Some(size.ok_or("--size: 2-20")?);
            }
            "--dir" => {
                let dir = PathBuf::from(value()?);
                let full = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
                o.overrides.directory = Some(full);
            }
            "chat" => o.command = Command::Chat,
            "control" => o.command = Command::Control,
            "sleep" => o.command = Command::Sleep,
            "trick" => {
                let trick = args.peek().and_then(|name| Trick::named(name));
                if trick.is_some() {
                    args.next();
                }
                o.command = Command::Trick(trick);
            }
            "settings" => o.command = Command::Settings,
            "quit" => o.command = Command::Quit,
            _ => return Err(format!("{a} ?")),
        }
    }
    Ok(Some(o))
}

fn main() -> glib::ExitCode {
    // Yardım metni de seçili dilde çıksın. Ayar hatası pencere açılınca gösterilir.
    let overrides = Overrides::default();
    config::set(config::load(&overrides).unwrap_or_else(|_| config::fallback(&overrides)));
    let options = match parse_args(std::env::args().skip(1)) {
        Ok(Some(o)) => o,
        Ok(None) => {
            print!("{}", t().help);
            return glib::ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("clawd: {e}\nclawd --help");
            return glib::ExitCode::from(2);
        }
    };

    // Tek kopya çalışır: ikinci çağrı komutunu açık olana iletip çıkar.
    let app = gtk4::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    if let Err(e) = app.register(gio::Cancellable::NONE) {
        eprintln!("clawd: {e}");
        return glib::ExitCode::FAILURE;
    }
    if options.command == Command::Quit && !app.is_remote() {
        return glib::ExitCode::SUCCESS;
    }

    let pet: Rc<RefCell<Option<Rc<Pet>>>> = Rc::default();
    app.connect_command_line(move |app, line| {
        let args = line.arguments().into_iter().skip(1);
        let Ok(Some(o)) = parse_args(args.map(|a| a.to_string_lossy().into_owned())) else {
            return glib::ExitCode::from(2);
        };
        let existing = pet.borrow().clone();
        let p = match existing {
            Some(p) => p,
            None => {
                if !gtk4_layer_shell::is_supported() {
                    eprintln!("clawd: {}", t().unsupported);
                    return glib::ExitCode::FAILURE;
                }
                let p = Pet::new(app, &o);
                // Önceki sefer düzgün kapanmadıysa kaydedilmeyecek sohbetler kalmış olabilir.
                history::discard(None);
                pet.replace(Some(p.clone()));
                p
            }
        };
        p.run(o.command);
        glib::ExitCode::SUCCESS
    });
    // Komutunu açık olana ileten kopya, onun süren sohbetini silmesin.
    let is_primary = !app.is_remote();
    let code = app.run();
    if is_primary {
        history::discard_on_exit();
    }
    code
}

/// Yengecin kendisi: ekranları, çizimi, girdiyi ve sohbeti birbirine bağlar.
struct Pet {
    app: gtk4::Application,
    _hold: gio::ApplicationHoldGuard,
    menu: gio::Menu,
    css: gtk4::CssProvider,
    overrides: Overrides,
    config_monitor: RefCell<Option<gio::FileMonitor>>,
    /// Soldan sağa, `Crab` içindeki sırayla aynı.
    screens: RefCell<Vec<Rc<Screen>>>,
    next_id: Cell<u32>,
    chat: Rc<Chat>,
    crab: RefCell<Crab>,
    /// Yengecin son görüldüğü ekran ve oradaki konumu. Düzen değişince buraya döner.
    home: Cell<Option<(u32, f64)>>,
    /// Kullanıcının seçtiği uyku yeri. `None` ise sağ alt köşe.
    bed: RefCell<Option<Bed>>,
    /// Yengeç daha gelmeden verilen komut.
    pending: Cell<Command>,
    toast: RefCell<Option<String>>,
    toast_serial: Cell<u32>,
    /// Kare hızında güncelleme, yengecin bulunduğu ekranın saatine bağlıdır.
    tick: RefCell<Option<(u32, gtk4::TickCallbackId)>>,
    last_step: Cell<Instant>,
    drag: RefCell<Drag>,
    pending_click: RefCell<Option<glib::SourceId>>,
}

#[derive(Default)]
struct Drag {
    grab: (f64, f64),
    armed: bool,
    trail: Vec<(Instant, f64, f64)>,
}

/// Fare konumu: şerit üzerinde (yengeçle aynı eksen) ve masaüstünde (hız için).
struct Point {
    strip: (f64, f64),
    desktop: (f64, f64),
}

impl Pet {
    fn new(app: &gtk4::Application, o: &Options) -> Rc<Self> {
        let display = gdk::Display::default().expect("ekran yok");
        let css = gtk4::CssProvider::new();
        gtk4::style_context_add_provider_for_display(
            &display,
            &css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        let _ = config::create_if_missing()
            .inspect_err(|e| eprintln!("clawd: {}: {e}", config::path().display()));
        let problem = match config::load(&o.overrides) {
            Ok(c) => {
                config::set(c);
                None
            }
            Err(e) => {
                config::set(config::fallback(&o.overrides));
                Some(e)
            }
        };

        let pet = Rc::new_cyclic(|weak: &Weak<Pet>| {
            let on_chat = weak.clone();
            Pet {
                app: app.clone(),
                _hold: app.hold(),
                menu: gio::Menu::new(),
                css,
                overrides: o.overrides.clone(),
                config_monitor: RefCell::default(),
                screens: RefCell::default(),
                next_id: Cell::new(0),
                chat: Chat::new(app, move |s| {
                    if let Some(p) = on_chat.upgrade() {
                        p.on_chat(s);
                    }
                }),
                crab: RefCell::new(Crab::new(0.0, 0.0, habits())),
                home: Cell::new(None),
                bed: RefCell::new(Bed::load()),
                pending: Cell::new(Command::Start),
                toast: RefCell::default(),
                toast_serial: Cell::new(0),
                tick: RefCell::default(),
                last_step: Cell::new(Instant::now()),
                drag: RefCell::default(),
                pending_click: RefCell::default(),
            }
        });
        pet.connect_actions();
        pet.apply_config();
        pet.watch_config();
        pet.sync_screens();
        // Ekran takılınca veya çıkarılınca katmanlar yenilenir.
        display.monitors().connect_items_changed({
            let weak = Rc::downgrade(&pet);
            // Yeni takılan ekranın boyutu biraz sonra belli olur, o yüzden tekrar bakılır.
            move |_, _, _, _| [0, 300, 1500].iter().for_each(|&ms| sync_later(&weak, ms))
        });
        pet.choose_start();
        if let Some(e) = problem {
            pet.report_config_error(&e);
        }

        // Durgunken saniyede 10 güncelleme yeter (göz kırpma, uyku, düşünme). Yengeç tam
        // ekran bir pencerenin arkasındaysa ekran saati durur, o zaman da buradan yürür.
        let weak = Rc::downgrade(&pet);
        glib::timeout_add_local(Duration::from_millis(100), move || {
            let Some(p) = weak.upgrade() else { return glib::ControlFlow::Break };
            let stalled = p.last_step.get().elapsed() > Duration::from_millis(150);
            if stalled || p.tick.borrow().is_none() {
                p.advance();
                p.wake();
            }
            glib::ControlFlow::Continue
        });
        pet
    }

    /// Geçerli ayarları pencereye, menüye, yengece ve sohbete yansıtır.
    fn apply_config(self: &Rc<Self>) {
        let c = config::get();
        let accent = c.look.color;
        // Koyu bir renk seçilirse düğme yazısı açık olur.
        let light = 0.3 * accent.red() + 0.59 * accent.green() + 0.11 * accent.blue();
        let on_accent = if light > 0.4 { "#1f1a18" } else { "#f5ece6" };
        self.css.load_from_string(&format!(
            "@define-color clawd_accent {accent};\n@define-color clawd_on_accent {on_accent};\n{}",
            include_str!("style.css")
        ));

        self.menu.remove_all();
        for (text, action) in [
            (t().chat, "app.chat"),
            (t().new_chat, "app.new-chat"),
            (t().control, "app.control"),
            (t().sleep, "app.sleep"),
            (t().sleep_here, "app.sleep-here"),
            (t().sleep_corner, "app.sleep-corner"),
            (t().next_screen, "app.next-monitor"),
            (t().trick, "app.trick"),
            (t().settings, "app.settings"),
            (t().quit, "app.quit"),
        ] {
            self.menu.append(Some(text), Some(action));
        }

        let size = c.look.size;
        self.crab.borrow_mut().configure((COLS * size) as f64, (ROWS * size) as f64, habits());
        self.chat.apply_config();
        self.wake();
        self.refresh();
    }

    /// Ayar dosyası kaydedilince yeniden okur.
    fn watch_config(self: &Rc<Self>) {
        let file = gio::File::for_path(config::path());
        let monitor = file.monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE);
        let Ok(monitor) = monitor else { return };
        let weak = Rc::downgrade(self);
        let changes = Rc::new(Cell::new(0u32));
        monitor.connect_changed(move |_, _, _, _| {
            // Kaydetme birkaç olay üretir, sonuncusu beklenir.
            let turn = changes.get().wrapping_add(1);
            changes.set(turn);
            let (weak, changes) = (weak.clone(), changes.clone());
            glib::timeout_add_local_once(Duration::from_millis(200), move || {
                if let Some(p) = weak.upgrade().filter(|_| changes.get() == turn) {
                    p.reload_config();
                }
            });
        });
        self.config_monitor.replace(Some(monitor));
    }

    fn reload_config(self: &Rc<Self>) {
        match config::load(&self.overrides) {
            Ok(c) => {
                // Hata, dosya eski haline döndürülerek de düzeltilmiş olabilir.
                let recovered = self.chat.set_config_error(None);
                let changed = c != *config::get();
                if changed {
                    config::set(c);
                    self.apply_config();
                }
                // Sohbet açıkken bildirim balonun altında kalır.
                if (changed || recovered) && !self.chat.is_open() {
                    self.show_toast(t().config_applied, 3);
                }
            }
            // Eski ayarlarla devam eder.
            Err(e) => self.report_config_error(&e),
        }
    }

    fn report_config_error(self: &Rc<Self>, error: &str) {
        let text = t().config_error.replace("{}", error);
        eprintln!("clawd: {text}");
        self.chat.set_config_error(Some(&text));
        if !self.chat.is_open() {
            self.show_toast(&text, 20);
        }
    }

    fn open_settings(self: &Rc<Self>) {
        let file = config::path();
        let opened = config::create_if_missing().map_err(|e| e.to_string()).and_then(|()| {
            let uri = gio::File::for_path(&file).uri();
            gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE)
                .map_err(|e| e.message().to_owned())
        });
        if opened.is_err() {
            // Metin düzenleyici bulunamadı, en azından yerini söyle.
            self.show_toast(&file.display().to_string(), 20);
        }
    }

    /// Yengecin ilk düşeceği ekranı seçer: istenen ekran ya da kullanıcının bulunduğu.
    fn choose_start(self: &Rc<Self>) {
        let name = &config::get().behavior.start_screen;
        if !name.is_empty() {
            let found = monitors().into_iter().find(|m| m.connector().as_deref() == Some(name));
            if found.is_some() {
                self.start_on(found.as_ref());
                return;
            }
            eprintln!("clawd: {name} ?");
        }
        // Etkin ekran doğrudan sorulamaz. Ekranı belirtilmemiş görünmez bir pencere
        // açınca masaüstü onu etkin ekrana koyar.
        let probe = gtk4::Window::builder()
            .css_classes(["clawd"])
            .default_width(1)
            .default_height(1)
            .build();
        probe.init_layer_shell();
        probe.set_namespace(Some("clawd-probe"));
        probe.set_layer(Layer::Bottom);
        probe.present();
        if let Some(surface) = probe.surface() {
            let weak = Rc::downgrade(self);
            surface.connect_enter_monitor(move |_, m| {
                let (weak, m) = (weak.clone(), m.clone());
                glib::idle_add_local_once(move || {
                    if let Some(p) = weak.upgrade() {
                        p.start_on(Some(&m));
                    }
                });
            });
        }
        let p = self.clone();
        glib::timeout_add_local_once(Duration::from_millis(500), move || {
            p.start_on(None);
            probe.destroy();
        });
    }

    fn start_on(self: &Rc<Self>, monitor: Option<&gdk::Monitor>) {
        if self.crab.borrow().is_placed() || self.screens.borrow().is_empty() {
            return;
        }
        let i = self
            .screens
            .borrow()
            .iter()
            .position(|s| Some(&s.monitor) == monitor)
            .unwrap_or(0);
        // Gelen komut yere inince çalışır.
        self.crab.borrow_mut().enter(i);
        self.wake();
        self.refresh();
    }

    fn drop_on(&self, screen: usize, fraction: f64) {
        let Some(width) = self.screens.borrow().get(screen).map(|s| s.size().0) else { return };
        let mut c = self.crab.borrow_mut();
        let x = c.offset(screen) + width as f64 * fraction;
        c.drop_at(x);
    }

    /// Katmanları bağlı ekranlarla eşitler: yenileri açar, çıkarılanları kapatır.
    fn sync_screens(self: &Rc<Self>) {
        let old = self.screens.take();
        let controlled = self.crab.borrow().is_controlled();
        let mut added = vec![];
        let screens: Vec<Rc<Screen>> = monitors()
            .iter()
            .map(|m| match old.iter().find(|s| s.monitor == *m) {
                Some(s) => s.clone(),
                None => {
                    let id = self.next_id.get();
                    self.next_id.set(id + 1);
                    let s = Rc::new(Screen::new(&self.app, id, m, &self.menu));
                    added.push(s.clone());
                    s
                }
            })
            .collect();
        let lost = old.iter().any(|s| !screens.iter().any(|n| n.id == s.id));
        if lost {
            // Saat ve sürükleme kapanan pencereye bağlı olabilir.
            self.stop_tick();
            self.drag.take();
            self.chat.close();
        }
        self.screens.replace(screens);
        for s in &added {
            self.connect_screen(s);
            s.set_keyboard(controlled);
            s.window.present();
        }
        self.relayout();
    }

    /// Ekran boyutları değişince yengeci bulunduğu ekranda tutar.
    fn relayout(self: &Rc<Self>) {
        let sizes: Vec<(f64, f64)> = self
            .screens
            .borrow()
            .iter()
            .map(|s| (s.size().0 as f64, s.size().1 as f64))
            .collect();
        if sizes.is_empty() {
            return;
        }
        self.crab.borrow_mut().set_screens(sizes.clone());
        self.place_bed();
        if let Some((id, local)) = self.home.get() {
            let i = self.screens.borrow().iter().position(|s| s.id == id);
            match i {
                Some(i) => {
                    let mut c = self.crab.borrow_mut();
                    let x = c.offset(i) + local.min(sizes[i].0 - 1.0);
                    c.shift_to(x);
                }
                // Bulunduğu ekran çıkarıldı.
                None => self.drop_on(0, 0.5),
            }
        }
        self.wake();
        self.refresh();
    }

    fn set_bed(&self, bed: Option<Bed>) {
        if let Err(e) = Bed::save(bed.as_ref()) {
            eprintln!("clawd: {}: {e}", Bed::path().display());
        }
        self.bed.replace(bed);
        self.place_bed();
    }

    /// Seçilen yerin ekranı takılı değilse yengeç köşede uyur.
    fn place_bed(&self) {
        let bed = self.bed.borrow();
        let mut c = self.crab.borrow_mut();
        let x = bed.as_ref().and_then(|b| {
            let screens = self.screens.borrow();
            let i = screens.iter().position(|s| s.name() == b.screen)?;
            Some(c.offset(i) + b.x.min(screens[i].size().0 as f64))
        });
        c.set_bed(x);
    }

    fn connect_screen(self: &Rc<Self>, s: &Rc<Screen>) {
        let weak = Rc::downgrade(self);
        let screen = Rc::downgrade(s);
        s.stage.connect_resize({
            let weak = weak.clone();
            move |_, _| {
                if let Some(s) = screen.upgrade() {
                    s.forget_region();
                }
                let weak = weak.clone();
                glib::idle_add_local_once(move || {
                    if let Some(p) = weak.upgrade() {
                        p.relayout();
                    }
                });
            }
        });
        let handler = s.monitor.connect_geometry_notify({
            let weak = weak.clone();
            move |_| sync_later(&weak, 0)
        });
        s.geometry_handler.replace(Some(handler));
        // Ekran çıkarılınca masaüstü pencereyi kapatmak ister; karar sync_screens'indir.
        s.window.connect_close_request(move |_| {
            sync_later(&weak, 500);
            glib::Propagation::Stop
        });
        self.connect_pointer(s);
        self.connect_keyboard(s);
    }

    /// Yengecin ortasının bulunduğu ekran ve oradaki `x`.
    fn current(&self) -> Option<(Rc<Screen>, f64)> {
        let (i, x) = self.crab.borrow().locate();
        self.screens.borrow().get(i).map(|s| (s.clone(), x))
    }

    fn stop_tick(&self) {
        if let Some((_, id)) = self.tick.take() {
            id.remove();
        }
    }

    /// Hareket varsa ekran karesi hızında güncellemeye geçer.
    fn wake(self: &Rc<Self>) {
        if !self.crab.borrow().is_lively() {
            return;
        }
        let Some((screen, _)) = self.current() else { return };
        let id = screen.id;
        match &*self.tick.borrow() {
            Some((on, _)) if *on == id => return,
            Some(_) => {}
            // Duruyordu: bekleme süresi harekete sayılmasın.
            None => self.last_step.set(Instant::now()),
        }
        self.stop_tick();
        let weak = Rc::downgrade(self);
        let tick = screen.stage.add_tick_callback(move |_, _| {
            let Some(p) = weak.upgrade() else { return glib::ControlFlow::Break };
            p.advance();
            let here = p.current().is_some_and(|(s, _)| s.id == id);
            if here && p.crab.borrow().is_lively() {
                return glib::ControlFlow::Continue;
            }
            // Durdu ya da öbür ekrana geçti. Break bu geri çağrıyı kendisi kaldırır.
            p.tick.take();
            p.wake();
            glib::ControlFlow::Break
        });
        self.tick.replace(Some((id, tick)));
    }

    fn advance(self: &Rc<Self>) {
        let now = Instant::now();
        let dt = (now - self.last_step.replace(now)).as_secs_f64().min(0.12);
        // Küçük adımlar yavaş karelerde de fiziği kararlı tutar.
        let steps = (dt / 0.01).ceil().max(1.0);
        for _ in 0..steps as usize {
            self.crab.borrow_mut().step(dt / steps);
        }
        self.refresh();
        if self.crab.borrow().is_gone() {
            self.app.quit();
        }
        if self.pending.get() != Command::Start && !self.crab.borrow().is_arriving() {
            self.run(self.pending.replace(Command::Start));
        }
    }

    fn refresh(&self) {
        let screens = self.screens.borrow().clone();
        let c = self.crab.borrow();
        let (here, local) = c.locate();
        let (x, y, pose) = (c.x.round() as i32, c.y.round() as i32, c.pose());
        let offsets: Vec<i32> = (0..screens.len()).map(|i| c.offset(i) as i32).collect();
        let placed = c.is_placed();
        drop(c);

        let look = config::get().look.clone();
        let cell = look.size;
        let (width, height) = (COLS * cell, ROWS * cell);
        let lift = pose.lift as i32 * cell / 10;
        let flip = screens
            .get(here)
            .is_some_and(|s| local as i32 + pose.emote.reach() * cell > s.size().0);
        let toast = self.toast.borrow().clone();
        for (i, s) in screens.iter().enumerate() {
            let frame = placed.then(|| Frame {
                left: x - offsets[i] - width / 2,
                top: s.size().1 - y - height - lift,
                cell,
                flip,
                color: look.color,
                eye_color: look.eye_color,
                pose,
            });
            s.show(frame, toast.as_deref().filter(|_| i == here));
        }
        if let Some(s) = screens.get(here).filter(|_| placed) {
            self.home.set(Some((s.id, local)));
            if self.chat.is_open() {
                self.chat.place(&s.monitor, x - offsets[here], y + height, s.size());
            }
        }
    }

    /// Bir penceredeki fare konumunu yengecin eksenine çevirir. Sürüklerken fare başka
    /// ekrana geçse de olaylar ilk pencereye gelir.
    fn point(&self, from: &Screen, x: f64, y: f64) -> Point {
        let g = from.monitor.geometry();
        let gx = g.x() as f64 + x;
        let gy = (g.y() + g.height()) as f64 - (from.size().1 as f64 - y);
        let screens = self.screens.borrow();
        let rects: Vec<_> = screens
            .iter()
            .map(|s| {
                let g = s.monitor.geometry();
                (g.x(), g.y(), g.width(), g.height())
            })
            .collect();
        let (i, lx, above) = locate_point(&rects, gx, gy).unwrap_or_default();
        Point { strip: (self.crab.borrow().offset(i) + lx, above), desktop: (gx, -gy) }
    }

    fn connect_pointer(self: &Rc<Self>, s: &Rc<Screen>) {
        let drag = gtk4::GestureDrag::new();
        let weak = Rc::downgrade(self);
        let screen = Rc::downgrade(s);
        drag.connect_drag_begin({
            let (weak, screen) = (weak.clone(), screen.clone());
            move |_, x, y| {
                let (Some(p), Some(s)) = (weak.upgrade(), screen.upgrade()) else { return };
                if !s.contains_crab(x, y) {
                    // Girdi bölgesinde yengeç dışında yalnızca bildirim var.
                    p.open_chat();
                    return;
                }
                let at = p.point(&s, x, y).strip;
                let c = p.crab.borrow();
                p.drag.replace(Drag {
                    grab: (c.x - at.0, c.y - at.1),
                    armed: true,
                    trail: vec![],
                });
            }
        });
        drag.connect_drag_update({
            let weak = weak.clone();
            move |g, dx, dy| {
                let (Some(p), Some(s)) = (weak.upgrade(), screen.upgrade()) else { return };
                let Some((sx, sy)) = g.start_point() else { return };
                let mut d = p.drag.borrow_mut();
                if !d.armed {
                    return;
                }
                let dragging = p.crab.borrow().is_dragging();
                if !dragging && dx.hypot(dy) < DRAG_THRESHOLD {
                    return;
                }
                if !dragging {
                    p.crab.borrow_mut().drag_start();
                }
                let at = p.point(&s, sx + dx, sy + dy);
                p.crab.borrow_mut().drag_to(at.strip.0 + d.grab.0, at.strip.1 + d.grab.1);
                let now = Instant::now();
                d.trail.push((now, at.desktop.0, at.desktop.1));
                d.trail.retain(|t| now - t.0 < Duration::from_millis(100));
                drop(d);
                p.wake();
            }
        });
        let release = {
            let weak = weak.clone();
            move || {
                let p = weak.upgrade()?;
                let d = p.drag.take();
                if !d.armed {
                    return None;
                }
                if !p.crab.borrow().is_dragging() {
                    return Some(p);
                }
                // Son 100 ms'deki hareket fırlatma hızını verir.
                let now = Instant::now();
                let v = match (d.trail.first(), d.trail.last()) {
                    (Some(a), Some(b)) if now - a.0 < Duration::from_millis(150) => {
                        let t = (now - a.0).as_secs_f64().max(0.016);
                        ((b.1 - a.1) / t, (b.2 - a.2) / t)
                    }
                    _ => (0.0, 0.0),
                };
                p.crab.borrow_mut().drag_end(v.0, v.1);
                p.wake();
                None
            }
        };
        drag.connect_drag_end({
            let release = release.clone();
            move |_, _, _| {
                if let Some(p) = release() {
                    p.clicked();
                }
            }
        });
        drag.connect_cancel(move |_, _| {
            release();
        });
        s.overlay.add_controller(drag);

        let right = gtk4::GestureClick::builder().button(3).build();
        right.connect_pressed({
            let (weak, screen) = (weak.clone(), Rc::downgrade(s));
            move |_, _, _, _| {
                if let (Some(p), Some(s)) = (weak.upgrade(), screen.upgrade()) {
                    p.crab.borrow_mut().set_held(true);
                    s.open_menu();
                }
            }
        });
        s.overlay.add_controller(right);
        s.connect_menu_closed(move || {
            if let Some(p) = weak.upgrade() {
                p.crab.borrow_mut().set_held(p.chat.is_open());
            }
        });
    }

    /// Tek tık sohbeti, çift tık klavye kontrolünü açar.
    fn clicked(self: &Rc<Self>) {
        if self.crab.borrow().is_leaving() {
            return;
        }
        // Terminaldeki gibi: her tıklamada başka bir numara.
        self.crab.borrow_mut().play(Trick::random());
        self.wake();
        if let Some(id) = self.pending_click.take() {
            id.remove();
            self.run(Command::Control);
            return;
        }
        let p = self.clone();
        let id = glib::timeout_add_local_once(DOUBLE_CLICK, move || {
            p.pending_click.take();
            p.run(Command::Chat);
        });
        self.pending_click.replace(Some(id));
    }

    fn connect_keyboard(self: &Rc<Self>, s: &Rc<Screen>) {
        let keys = gtk4::EventControllerKey::new();
        let weak = Rc::downgrade(self);
        let set_key = |p: &Rc<Pet>, key: gdk::Key, down: bool| {
            let mut k = p.crab.borrow().keys();
            match key.to_lower() {
                gdk::Key::Left | gdk::Key::a => k.left = down,
                gdk::Key::Right | gdk::Key::d => k.right = down,
                gdk::Key::Down | gdk::Key::s => k.down = down,
                gdk::Key::Shift_L | gdk::Key::Shift_R => k.run = down,
                _ => return false,
            }
            p.crab.borrow_mut().set_keys(k);
            p.wake();
            true
        };
        keys.connect_key_pressed({
            let weak = weak.clone();
            move |_, key, _, _| {
                let Some(p) = weak.upgrade() else { return glib::Propagation::Proceed };
                if !p.crab.borrow().is_controlled() {
                    return glib::Propagation::Proceed;
                }
                if set_key(&p, key, true) {
                    return glib::Propagation::Stop;
                }
                match key.to_lower() {
                    gdk::Key::space | gdk::Key::Up | gdk::Key::w => p.crab.borrow_mut().jump(),
                    gdk::Key::e => p.crab.borrow_mut().wave(),
                    gdk::Key::t => p.crab.borrow_mut().play(Trick::random()),
                    gdk::Key::Return | gdk::Key::KP_Enter => p.open_chat(),
                    gdk::Key::Escape => p.set_control(false),
                    _ => return glib::Propagation::Proceed,
                }
                p.wake();
                glib::Propagation::Stop
            }
        });
        keys.connect_key_released({
            let weak = weak.clone();
            move |_, key, _, _| {
                if let Some(p) = weak.upgrade()
                    && p.crab.borrow().is_controlled()
                    && !set_key(&p, key, false)
                    && matches!(key.to_lower(), gdk::Key::space | gdk::Key::Up | gdk::Key::w)
                {
                    p.crab.borrow_mut().end_jump();
                }
            }
        });
        s.window.add_controller(keys);
        // Klavye başka yere geçerse basılı kalmış tuş kalmasın. Öbür ekrandaki kendi
        // penceremize geçmiş olabilir, o yüzden odak yerleşince bakılır.
        s.window.connect_is_active_notify(move |_| {
            let weak = weak.clone();
            glib::timeout_add_local_once(Duration::from_millis(50), move || {
                let Some(p) = weak.upgrade() else { return };
                let active = p.screens.borrow().iter().any(|s| s.window.is_active());
                if !active && p.crab.borrow().is_controlled() {
                    p.crab.borrow_mut().set_keys(Default::default());
                }
            });
        });
    }

    fn connect_actions(self: &Rc<Self>) {
        let add = |name: &str, f: fn(&Rc<Pet>)| {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(p) = weak.upgrade() {
                    f(&p);
                }
            });
            self.app.add_action(&action);
        };
        add("chat", |p| p.open_chat());
        add("new-chat", |p| {
            p.chat.reset();
            p.open_chat();
        });
        add("control", |p| p.run(Command::Control));
        add("sleep", |p| p.run(Command::Sleep));
        add("sleep-here", |p| {
            let bed = p.current().map(|(s, x)| Bed { screen: s.name(), x });
            p.set_bed(bed);
            p.run(Command::Sleep);
        });
        add("sleep-corner", |p| {
            p.set_bed(None);
            p.run(Command::Sleep);
        });
        add("next-monitor", |p| p.next_monitor());
        add("trick", |p| p.run(Command::Trick(None)));
        add("settings", |p| p.run(Command::Settings));
        add("quit", |p| p.run(Command::Quit));
    }

    fn run(self: &Rc<Self>, command: Command) {
        if !self.crab.borrow().is_placed() && command != Command::Quit {
            if command != Command::Start {
                self.pending.set(command);
            }
            return;
        }
        // Yeni komut, açılışta bekleyenin yerine geçer.
        self.pending.set(Command::Start);
        if self.crab.borrow().is_leaving() {
            if command == Command::Quit {
                self.app.quit();
                return;
            }
            // Giderken çağrıldı: geri döner.
            let mut c = self.crab.borrow_mut();
            let x = c.x;
            c.drop_at(x);
        }
        match command {
            Command::Start => {}
            Command::Chat if self.chat.is_open() => self.chat.close(),
            Command::Chat => self.open_chat(),
            Command::Control => {
                let on = !self.crab.borrow().is_controlled();
                self.set_control(on);
            }
            Command::Sleep => {
                self.chat.close();
                self.set_control(false);
                self.crab.borrow_mut().sleep();
            }
            Command::Trick(trick) => {
                self.crab.borrow_mut().play(trick.unwrap_or_else(Trick::random));
            }
            Command::Settings => self.open_settings(),
            Command::Quit => {
                self.chat.stop();
                if !self.crab.borrow().is_placed() {
                    self.app.quit();
                    return;
                }
                self.chat.close();
                self.hide_toast();
                self.set_control(false);
                // Veda bitince `advance` uygulamayı kapatır.
                self.crab.borrow_mut().leave();
            }
        }
        self.wake();
        self.refresh();
    }

    /// Klavyeyi masaüstü yalnızca etkin ekrana verdiği için bütün katmanlar ister:
    /// hangi ekranda olursan ol tuşlar yengece gelir.
    fn set_control(&self, on: bool) {
        if on {
            self.chat.close();
            self.hide_toast();
        }
        self.crab.borrow_mut().set_controlled(on);
        for s in self.screens.borrow().iter() {
            s.set_keyboard(on);
        }
    }

    fn open_chat(&self) {
        self.hide_toast();
        if self.crab.borrow().is_controlled() {
            self.set_control(false);
        }
        if let Some((screen, _)) = self.current() {
            self.chat.open(&screen.monitor);
        }
        self.refresh();
    }

    fn on_chat(self: &Rc<Self>, signal: Signal) {
        match signal {
            Signal::Opened => self.crab.borrow_mut().set_held(true),
            Signal::Closed => self.crab.borrow_mut().set_held(false),
            Signal::Started => self.crab.borrow_mut().set_busy(true),
            Signal::Working(work) => self.crab.borrow_mut().set_work(work),
            Signal::Offline => {
                self.crab.borrow_mut().set_work(crab::Work::Think);
                if !self.chat.is_open() {
                    self.show_toast(t().offline, 20);
                }
            }
            Signal::Stopped => self.crab.borrow_mut().set_busy(false),
            Signal::Finished { is_error } => {
                self.crab.borrow_mut().set_busy(false);
                if !is_error {
                    self.crab.borrow_mut().celebrate();
                }
                if !self.chat.is_open() {
                    self.show_toast(if is_error { t().problem } else { t().answer_ready }, 20);
                }
            }
        }
        self.wake();
    }

    fn show_toast(self: &Rc<Self>, text: &str, seconds: u32) {
        self.toast.replace(Some(text.to_owned()));
        let serial = self.toast_serial.get() + 1;
        self.toast_serial.set(serial);
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_secs(seconds.into()), move || {
            if let Some(p) = weak.upgrade()
                && p.toast_serial.get() == serial
            {
                p.hide_toast();
            }
        });
        self.refresh();
    }

    fn hide_toast(&self) {
        self.toast.replace(None);
        self.refresh();
    }

    /// Sıradaki ekranın ortasına yürür, son ekrandaysa başa döner.
    fn next_monitor(self: &Rc<Self>) {
        let count = self.screens.borrow().len();
        if count < 2 {
            return;
        }
        let next = (self.crab.borrow().locate().0 + 1) % count;
        let width = self.screens.borrow()[next].size().0 as f64;
        self.chat.close();
        self.set_control(false);
        let mut c = self.crab.borrow_mut();
        let x = c.offset(next) + width / 2.0;
        c.go_to(x);
        drop(c);
        self.wake();
    }
}

/// Uyku yeri: ekranın adı ve o ekrandaki `x`.
#[derive(Clone, PartialEq, Debug)]
struct Bed {
    screen: String,
    x: f64,
}

impl Bed {
    fn path() -> PathBuf {
        glib::user_data_dir().join("clawd/bed")
    }

    fn parse(text: &str) -> Option<Bed> {
        let (screen, x) = text.trim().rsplit_once(' ')?;
        let x = x.parse().ok().filter(|x: &f64| x.is_finite())?;
        Some(Bed { screen: screen.to_owned(), x })
    }

    fn load() -> Option<Bed> {
        Bed::parse(&std::fs::read_to_string(Bed::path()).ok()?)
    }

    fn save(bed: Option<&Bed>) -> std::io::Result<()> {
        let path = Bed::path();
        let Some(b) = bed else {
            return match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, format!("{} {:.0}\n", b.screen, b.x))
    }
}

fn habits() -> Habits {
    let b = &config::get().behavior;
    Habits {
        wander: b.wander,
        walk_speed: b.walk_speed,
        sleep_after: Some(b.sleep_after * 60.0).filter(|s| *s > 0.0),
    }
}

fn sync_later(weak: &Weak<Pet>, millis: u64) {
    let weak = weak.clone();
    glib::timeout_add_local_once(Duration::from_millis(millis), move || {
        if let Some(p) = weak.upgrade() {
            p.sync_screens();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Result<Option<Options>, String> {
        parse_args(s.split_whitespace().map(String::from))
    }

    #[test]
    fn bed_file() {
        let bed = Bed { screen: "eDP-1".into(), x: 640.0 };
        assert_eq!(Bed::parse("eDP-1 640\n"), Some(bed));
        for bad in ["", "eDP-1", "eDP-1 x", "eDP-1 NaN"] {
            assert_eq!(Bed::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn arguments() {
        let o = parse("--size 8 --output DP-1 --dir / control").unwrap().unwrap();
        assert_eq!((o.overrides.size, o.command), (Some(8), Command::Control));
        assert_eq!(o.overrides.start_screen.as_deref(), Some("DP-1"));
        assert_eq!(o.overrides.directory, Some(PathBuf::from("/")));
        assert!(parse("--help").unwrap().is_none());
        let command = |s| parse(s).unwrap().unwrap().command;
        assert_eq!(command("trick"), Command::Trick(None));
        assert_eq!(command("trick coin-hop"), Command::Trick(Some(Trick::CoinHop)));
        for bad in ["--size 99", "--size", "zıpla", "--dir /yok/boyle", "trick uç"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
