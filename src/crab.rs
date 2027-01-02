//! Yengecin davranışı ve fiziği. GTK'dan bağımsızdır, böylece ekransız test edilir.
//! `x` yengecin orta noktası, `y` ise yerden yüksekliğidir (yukarı pozitif, piksel).
//! Ekranlar soldan sağa uç uca eklenir: `x` hepsini kapsayan tek bir şerit üzerindedir.

use crate::anim::{Body, FAREWELL, Player, Trick};

const GRAVITY: f64 = 2200.0;
const JUMP_SPEED: f64 = 820.0;
const CONTROL_SPEED: f64 = 260.0;
const RUN_SPEED: f64 = 560.0;
const MAX_THROW: f64 = 2200.0;
const LONG_NAP: f64 = 600.0;

// Gövdenin esnemesi bir yaydır: açısal hızı ve sönümü (1: hiç sallanmadan durur).
const FLEX_RATE: f64 = 30.0;
const FLEX_DAMPING: f64 = 0.3;
/// Yerde hızlanma ve frenleme, savrulurken kayma (piksel/sn²).
const GRIP: f64 = 2400.0;
const SLIDE: f64 = 1300.0;
/// Fırlatılınca yandan hızının piksel başına döndürdüğü derece.
const ROLL: f64 = 0.45;
const MAX_SPIN: f64 = 1100.0;
/// Bundan hızlı çarparsa sersemler.
const OUCH: f64 = 900.0;
/// Koşarken duvara bundan hızlı girerse geri teper.
const BONK: f64 = 400.0;
/// Yere inmeden bu kadar önce basılan zıplama tuşu unutulmaz.
const JUMP_MEMORY: f64 = 0.18;
/// Zıplama tuşuna kısa basınca hızın kalan oranı.
const SHORT_JUMP: f64 = 0.72;

// Girişin anları (saniye): kum kabarır, gözleri çıkar, etrafa bakar, siner, fırlar.
const PEEK: f64 = 1.1;
const DUCK: f64 = 2.6;
const BURST: f64 = 2.85;
/// Fırlayınca kumun dağılma süresi.
const SETTLE: f64 = 0.7;
const BURST_SPEED: f64 = 950.0;

/// Aynı anda uçuşan en çok toz ve kum tanesi.
const MAX_BITS: usize = 28;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Keys {
    pub left: bool,
    pub right: bool,
    pub run: bool,
    pub down: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Idle { left: f64 },
    /// `nap` doluysa varınca o kadar saniye uyur.
    Walk { target: f64, speed: f64, nap: Option<f64> },
    Sleep { left: f64 },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Eyes {
    Open,
    Closed,
    Happy,
    /// Yukarı bakar.
    Up,
    /// Sağ gözünü kırpar.
    Wink,
    /// Canı yandı: `> <`
    Ouch,
}

/// Yapay zekâ çalışırken yengecin yaptığı iş.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Work {
    Think,
    /// Dosya okuyor ya da yazıyor: kâğıt taşır.
    File,
    /// Komut ya da başka bir araç çalışıyor: laptopta yazar.
    Computer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Front,
    /// Çömelmiş: kolları ve bacakları görünmez.
    Squashed,
    /// `anim::TURNS` içindeki kare.
    Turned(u8),
    Gone,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Emote {
    None,
    /// Düşünüyor: yanan nokta sayısı.
    Dots(u8),
    Zzz(u8),
    /// Klavye kontrolü açık.
    Arrow(bool),
    /// Ayaklarının dibinde toz.
    Dust,
    /// Kaybolduğu yerde dağılan toz bulutu.
    Puff,
    /// Elinde kâğıt var; `true` ise biraz yukarıda.
    Paper(bool),
    /// Laptopta yazıyor: 2,4 saniyelik döngünün onda biri saniyelik adımı.
    Laptop(u8),
}

impl Emote {
    /// Simgenin yengecin ortasından yana doğru uzandığı yer (hücre).
    pub fn reach(self) -> i32 {
        match self {
            Emote::Paper(_) => 17,
            _ => 13,
        }
    }
}

/// Havada uçuşan toz ya da kum tanesi. Yeri yengecin ayaklarının ortasına göredir (piksel,
/// yukarı pozitif). Boyu onda bir hücredir; 0 ise tane yoktur.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Speck {
    pub x: i16,
    pub y: i16,
    pub size: u8,
    pub sand: bool,
}

/// İçinden çıktığı kum tümseği. Yeri yengecin ayaklarının ortasına göredir (piksel).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mound {
    pub x: i16,
    pub y: i16,
    /// Tam boyunun yüzdesi.
    pub height: u8,
}

/// Tek bir karede çizilecek duruş. İki kare eşitse yeniden çizmeye gerek yoktur.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pose {
    pub shape: Shape,
    /// Numara yaparken yerden yükseklik (onda bir hücre). Eksi ise yerin altındadır.
    pub lift: i16,
    pub look: i8,
    pub eyes: Eyes,
    /// Her bacağın uzunluğu (hücre).
    pub legs: [u8; 4],
    /// Kolların yukarı kayması (hücre).
    pub arms: [i8; 2],
    /// Gövdenin aşağı çökmesi (hücre).
    pub drop: i8,
    pub emote: Emote,
    /// Ortası etrafında saat yönünde dönüş (onda bir derece).
    pub turn: i16,
    /// Binde cinsinden esneme: eksi ise basık ve geniş, artı ise ince ve uzun.
    pub flex: i16,
    /// Esnerken yerinde kalan kenar: yatayda -1 sol, 1 sağ; dikeyde -1 üst, 1 alt; 0 orta.
    pub anchor: (i8, i8),
    pub specks: [Speck; MAX_BITS],
    pub mound: Option<Mound>,
}

/// Ayarlardan gelen huylar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Habits {
    pub wander: bool,
    pub walk_speed: f64,
    /// Kaç saniye ilgilenilmezse uykusu gelir. `None` ise kendiliğinden uyumaz.
    pub sleep_after: Option<f64>,
}

/// Açılıştaki giriş: ekranın ortasında, kumun altından çıkar.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Entrance {
    screen: usize,
    clock: f64,
    /// Kumdan fırladığı an ve yer.
    burst: Option<(f64, f64)>,
}

impl Entrance {
    fn since_burst(&self) -> Option<f64> {
        self.burst.map(|(at, _)| self.clock - at)
    }

    /// Tümseğin boyu, 0-1. Üç kabarmada büyür, yengeç fırlayınca çöker.
    fn mound(&self) -> f64 {
        let rise = |t: f64| {
            let heaves = (t / PEEK).min(1.0) * 3.0;
            let part = ((heaves.fract()) * 2.5).min(1.0);
            (heaves.floor() + part * part * (3.0 - 2.0 * part)).min(3.0) / 3.0
        };
        match self.burst {
            None => rise(self.clock),
            Some((at, _)) => {
                let left = 1.0 - ((self.clock - at) / SETTLE).min(1.0);
                rise(at) * left * left
            }
        }
    }

    /// Kum şu an içeriden itiliyor mu?
    fn is_heaving(&self) -> bool {
        let t = self.clock;
        self.burst.is_none() && ((t < PEEK && (t / PEEK * 3.0).fract() < 0.45) || t > DUCK)
    }

    /// Yengecin kumun altındaki derinliği (hücre, eksi).
    fn depth(&self) -> f64 {
        const HIDDEN: f64 = -11.0;
        const EYES: f64 = -3.0;
        const LOW: f64 = -7.5;
        let slide = |from: f64, to: f64, part: f64| {
            let p = part.clamp(0.0, 1.0);
            // Hedefi azıcık aşıp geri gelir.
            let back = 1.0 + 2.2 * (p - 1.0).powi(3) + 1.2 * (p - 1.0).powi(2);
            from + (to - from) * back
        };
        let buried = |t: f64| match t {
            t if t < PEEK => HIDDEN,
            t if t < DUCK => slide(HIDDEN, EYES, (t - PEEK) / 0.3),
            t => slide(EYES, LOW, (t - DUCK) / 0.15),
        };
        match self.burst {
            None => buried(self.clock),
            // Fizik yerden başlatır; aradaki fark ilk anda hızla kapanır.
            Some((at, _)) => buried(at) * (1.0 - (self.clock - at) / 0.1).max(0.0),
        }
    }
}

/// Havadayken nasıl döner ve inince ne yapar?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Flight {
    /// Kendi zıpladı: yönüne göre hafif eğilir, inişi bacaklarıyla karşılar.
    Steady,
    /// Kumdan fırladı: bir takla atıp ayaklarının üstüne iner.
    Flip,
    /// Fırlatıldı ya da düştü: yuvarlanır ve seker.
    Tumble,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Floor,
    Ceiling,
    Left,
    Right,
}

impl Side {
    /// Çarpınca gövdenin esnediği yön.
    fn push(self) -> f64 {
        match self {
            Side::Floor | Side::Ceiling => -1.0,
            Side::Left | Side::Right => 1.0,
        }
    }
}

/// Bir yüzeye dayanmış, yay gibi sıkışıyor. Gövde eski boyuna dönünce `out` hızıyla ayrılır.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Contact {
    side: Side,
    out: f64,
    /// Çarpma değil, zıplamak için çömelme.
    is_jump: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Bit {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    age: f64,
    life: f64,
    /// Hücre.
    size: f64,
    sand: bool,
}

/// Aynı duruşun -180 ile 180 arasındaki açısı.
fn upright(tilt: f64) -> f64 {
    tilt - (tilt / 360.0).round() * 360.0
}

const DUST: Bit = Bit {
    x: 0.0,
    y: 0.0,
    vx: 0.0,
    vy: 0.0,
    age: 0.0,
    life: 0.45,
    size: 1.2,
    sand: false,
};

/// Sönümlü yayın bir adımı: yeni konum ve hız.
fn spring(at: f64, v: f64, rest: f64, rate: f64, damping: f64, dt: f64) -> (f64, f64) {
    let v = v + (rate * rate * (rest - at) - 2.0 * damping * rate * v) * dt;
    (at + v * dt, v)
}

fn approach(from: f64, to: f64, step: f64) -> f64 {
    from + (to - from).clamp(-step, step)
}

const PLAIN: Pose = Pose {
    shape: Shape::Front,
    lift: 0,
    look: 0,
    eyes: Eyes::Open,
    legs: [2; 4],
    arms: [0; 2],
    drop: 0,
    emote: Emote::None,
    turn: 0,
    flex: 0,
    anchor: (0, 1),
    specks: [Speck { x: 0, y: 0, size: 0, sand: false }; MAX_BITS],
    mound: None,
};

pub struct Crab {
    habits: Habits,
    pub x: f64,
    pub y: f64,
    vx: f64,
    vy: f64,
    /// Her ekranın eni ve boyu, soldan sağa.
    screens: Vec<(f64, f64)>,
    /// İlk ekrana bırakılana kadar yengeç görünmez.
    placed: bool,
    /// Seçilmiş uyku yeri. `None` ise bulunduğu ekranın sağ alt köşesi.
    bed: Option<f64>,
    half_w: f64,
    height: f64,
    act: Act,
    keys: Keys,
    controlled: bool,
    dragging: bool,
    busy: bool,
    work: Work,
    held: bool,
    trick: Option<Player>,
    entrance: Option<Entrance>,
    /// Esneme (`Pose::flex`, 1 = iki katı) ve hızı.
    flex: f64,
    flex_v: f64,
    /// Saat yönünde eğim (derece) ve hızı.
    tilt: f64,
    spin: f64,
    flight: Flight,
    contact: Option<Contact>,
    /// Sersemlik: bitene kadar tuş dinlemez.
    stun: f64,
    /// Basılmış ama henüz yapılmamış zıplama ne kadar daha geçerli?
    jump_wish: f64,
    /// Zıplama tuşu bırakılırsa kısalacak.
    can_shorten: bool,
    /// Sürüklenirken elin hızı.
    hand: (f64, f64),
    last_spot: (f64, f64),
    bits: Vec<Bit>,
    /// Bir sonraki kayma tozuna ya da kum tanesine kalan süre.
    next_bit: f64,
    leaving: bool,
    gone: bool,
    look: i8,
    clock: f64,
    last_touch: f64,
    walk_phase: f64,
    blink_in: f64,
    wave_left: f64,
    happy_left: f64,
}

impl Crab {
    pub fn new(width: f64, height: f64, habits: Habits) -> Self {
        Crab {
            habits,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            screens: vec![],
            placed: false,
            bed: None,
            half_w: width / 2.0,
            height,
            act: Act::Idle { left: 2.0 },
            keys: Keys::default(),
            controlled: false,
            dragging: false,
            busy: false,
            work: Work::Think,
            held: false,
            trick: None,
            entrance: None,
            flex: 0.0,
            flex_v: 0.0,
            tilt: 0.0,
            spin: 0.0,
            flight: Flight::Steady,
            contact: None,
            stun: 0.0,
            jump_wish: 0.0,
            can_shorten: false,
            hand: (0.0, 0.0),
            last_spot: (0.0, 0.0),
            bits: vec![],
            next_bit: 0.0,
            leaving: false,
            gone: false,
            look: 0,
            clock: 0.0,
            last_touch: 0.0,
            walk_phase: 0.0,
            blink_in: 3.0,
            wave_left: 0.0,
            happy_left: 0.0,
        }
    }

    pub fn set_screens(&mut self, screens: Vec<(f64, f64)>) {
        self.screens = screens;
        self.clamp();
    }

    pub fn configure(&mut self, width: f64, height: f64, habits: Habits) {
        self.half_w = width / 2.0;
        self.height = height;
        self.habits = habits;
        self.clamp();
    }

    pub fn is_placed(&self) -> bool {
        self.placed
    }

    /// Yengeci verilen noktaya yukarıdan bırakır.
    pub fn drop_at(&mut self, x: f64) {
        self.placed = true;
        self.dragging = false;
        self.leaving = false;
        self.gone = false;
        self.trick = None;
        self.entrance = None;
        self.contact = None;
        self.flight = Flight::Tumble;
        self.bits.clear();
        self.x = x;
        self.y = 300.0;
        (self.vx, self.vy) = (0.0, 0.0);
        (self.flex, self.flex_v, self.tilt, self.spin) = (0.0, 0.0, 0.0, 0.0);
        (self.stun, self.jump_wish) = (0.0, 0.0);
        self.act = Act::Idle { left: 2.0 };
        self.clamp();
    }

    /// Yengeci ilk kez ekrana getirir: o ekranın ortasında kumun altından çıkar.
    pub fn enter(&mut self, screen: usize) {
        self.drop_at(self.offset(screen));
        self.entrance = Some(Entrance { screen, clock: 0.0, burst: None });
        self.bury();
    }

    /// Girişi bitmedi ya da henüz yere inmedi.
    pub fn is_arriving(&self) -> bool {
        self.is_buried() || self.airborne() || self.contact.is_some()
    }

    fn is_buried(&self) -> bool {
        self.entrance.is_some_and(|e| e.burst.is_none())
    }

    /// Kumun altındaki yerine koyar. Ekranı çıkarıldıysa beklemeden fırlar.
    fn bury(&mut self) {
        let Some(e) = self.entrance else { return };
        let Some(&(w, _)) = self.screens.get(e.screen) else {
            self.burst();
            return;
        };
        self.x = self.offset(e.screen) + w / 2.0;
        self.y = 0.0;
    }

    /// Kumun altındaysa bir takla atarak dışarı fırlar.
    fn burst(&mut self) {
        let Some(e) = self.entrance.as_mut().filter(|e| e.burst.is_none()) else { return };
        e.burst = Some((e.clock, self.x));
        self.clamp();
        self.vx = 0.0;
        self.vy = BURST_SPEED;
        self.flight = Flight::Flip;
        self.flex = 0.25;
        self.act = Act::Idle { left: 3.0 };
        let way = if fastrand::bool() { 1.0 } else { -1.0 };
        self.plan_spin(way * 360.0 / self.air_time().max(0.1));
        self.spray(18, 1.0);
    }

    /// Ekran düzeni değişince yengeci aynı ekranda tutmak için kaydırır.
    pub fn shift_to(&mut self, x: f64) {
        if self.is_buried() {
            self.bury();
            return;
        }
        if self.x != x {
            self.x = x;
            if matches!(self.act, Act::Walk { .. }) {
                self.act = Act::Idle { left: 2.0 };
            }
        }
        self.clamp();
    }

    /// Ekranın şerit üzerindeki başlangıcı.
    pub fn offset(&self, screen: usize) -> f64 {
        self.screens.iter().take(screen).map(|s| s.0).sum()
    }

    /// Yengecin ortasının bulunduğu ekran ve o ekrandaki konumu.
    pub fn locate(&self) -> (usize, f64) {
        let mut x = self.x;
        let last = self.screens.len().saturating_sub(1);
        for (i, s) in self.screens.iter().enumerate() {
            if x < s.0 || i == last {
                return (i, x);
            }
            x -= s.0;
        }
        (0, x)
    }

    /// Kendi başına oraya yürür, gerekirse ekran değiştirir.
    pub fn go_to(&mut self, x: f64) {
        self.set_controlled(false);
        self.trick = None;
        let target = x.clamp(self.min_x(), self.max_x());
        self.held = false;
        self.act = Act::Walk { target, speed: CONTROL_SPEED, nap: None };
    }

    pub fn set_bed(&mut self, x: Option<f64>) {
        self.bed = x;
    }

    fn bed_x(&self) -> f64 {
        let x = self.bed.unwrap_or_else(|| {
            // Bir piksellik pay, yandaki ekrana taşmasını önler.
            self.offset(self.locate().0 + 1) - self.half_w - 1.0
        });
        x.clamp(self.min_x(), self.max_x())
    }

    /// Yatağına yürür ve orada uyur, zaten oradaysa hemen uyur.
    fn go_to_bed(&mut self, speed: f64, nap: f64) {
        let target = self.bed_x();
        self.act = if (target - self.x).abs() < 3.0 {
            Act::Sleep { left: nap }
        } else {
            Act::Walk { target, speed, nap: Some(nap) }
        };
    }

    fn min_x(&self) -> f64 {
        self.half_w
    }

    fn max_x(&self) -> f64 {
        (self.offset(self.screens.len()) - self.half_w).max(self.half_w)
    }

    fn ceiling(&self) -> f64 {
        let h = self.screens.get(self.locate().0).map_or(0.0, |s| s.1);
        (h - self.height).max(0.0)
    }

    fn clamp(&mut self) {
        if self.screens.is_empty() {
            return;
        }
        self.x = self.x.clamp(self.min_x(), self.max_x());
        self.y = self.y.clamp(0.0, self.ceiling());
    }

    fn airborne(&self) -> bool {
        self.y > 0.0 || self.vy > 0.0
    }

    pub fn is_controlled(&self) -> bool {
        self.controlled
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    pub fn is_asleep(&self) -> bool {
        matches!(self.act, Act::Sleep { .. })
    }

    /// Kullanıcı ilgilendi: uyanır ve uyku sayacı sıfırlanır.
    pub fn touch(&mut self) {
        self.last_touch = self.clock;
        self.burst();
        if self.is_asleep() {
            self.act = Act::Idle { left: 3.0 };
        }
    }

    pub fn wave(&mut self) {
        self.touch();
        self.wave_left = 1.2;
    }

    /// Çömelip zıplar. Havadaysa istek kısa bir süre hatırlanır, inince yapılır.
    pub fn jump(&mut self) {
        self.touch();
        if self.dragging || self.leaving {
            return;
        }
        if self.airborne() || self.contact.is_some() {
            self.jump_wish = JUMP_MEMORY;
            return;
        }
        self.trick = None;
        self.can_shorten = true;
        self.push_off(JUMP_SPEED);
    }

    /// Zıplama tuşu bırakıldı: erken bırakıldıysa alçak zıplar.
    pub fn end_jump(&mut self) {
        if !std::mem::take(&mut self.can_shorten) {
            return;
        }
        if let Some(c) = self.contact.as_mut().filter(|c| c.is_jump) {
            c.out *= SHORT_JUMP;
        } else if self.airborne() && self.vy > 0.0 {
            self.vy *= SHORT_JUMP;
        }
    }

    /// Önce çömelir, yay açılınca yerden ayrılır.
    fn push_off(&mut self, speed: f64) {
        self.jump_wish = 0.0;
        self.flight = Flight::Steady;
        self.flex = self.flex.min(-0.08);
        self.flex_v = -6.0 * speed / JUMP_SPEED;
        self.contact = Some(Contact { side: Side::Floor, out: speed, is_jump: true });
    }

    /// Yerdeyse durup bir numara yapar.
    pub fn play(&mut self, trick: Trick) {
        self.touch();
        if !self.is_arriving() && !self.dragging && !self.busy && !self.leaving {
            self.act = Act::Idle { left: 3.0 };
            self.trick = Some(Player::new(trick.keys()));
        }
    }

    /// Vedalaşıp ekrandan çıkar. Havadaysa önce yere iner.
    pub fn leave(&mut self) {
        self.set_controlled(false);
        self.set_busy(false);
        self.dragging = false;
        self.wave_left = 0.0;
        self.happy_left = 0.0;
        self.leaving = true;
    }

    pub fn is_leaving(&self) -> bool {
        self.leaving
    }

    /// Veda bitti, ekranda hiçbir şey kalmadı.
    pub fn is_gone(&self) -> bool {
        self.gone
    }

    pub fn sleep(&mut self) {
        self.set_controlled(false);
        self.trick = None;
        self.held = false;
        self.go_to_bed(CONTROL_SPEED, LONG_NAP);
    }

    pub fn set_controlled(&mut self, on: bool) {
        self.touch();
        if !self.leaving {
            self.trick = None;
        }
        self.controlled = on;
        self.keys = Keys::default();
        self.act = Act::Idle { left: 3.0 };
    }

    pub fn set_keys(&mut self, keys: Keys) {
        self.touch();
        if keys != Keys::default() {
            self.trick = None;
        }
        self.keys = keys;
    }

    pub fn keys(&self) -> Keys {
        self.keys
    }

    /// Claude yanıt üretirken yengeç yerinde durup düşünür.
    pub fn set_busy(&mut self, on: bool) {
        self.touch();
        self.busy = on;
        self.work = Work::Think;
        if on {
            self.trick = None;
        }
    }

    pub fn set_work(&mut self, work: Work) {
        self.work = work;
    }

    /// Sohbet ya da menü açıkken kendi başına gezmez.
    pub fn set_held(&mut self, on: bool) {
        // Kapanan menü, az önce menüden uyutulan yengeci uyandırmasın.
        if on {
            self.touch();
        }
        self.held = on;
    }

    pub fn celebrate(&mut self) {
        self.happy_left = 2.5;
        self.wave_left = 1.2;
        self.jump();
    }

    pub fn drag_start(&mut self) {
        if self.leaving {
            return;
        }
        self.touch();
        self.trick = None;
        self.dragging = true;
        self.contact = None;
        (self.vx, self.vy) = (0.0, 0.0);
        (self.stun, self.jump_wish) = (0.0, 0.0);
        self.tilt = upright(self.tilt);
        self.hand = (0.0, 0.0);
        self.last_spot = (self.x, self.y);
    }

    pub fn drag_to(&mut self, x: f64, y: f64) {
        self.x = x;
        self.y = y;
        self.clamp();
    }

    /// Bırakıldığı andaki fare hızıyla fırlatılır.
    pub fn drag_end(&mut self, vx: f64, vy: f64) {
        self.dragging = false;
        self.vx = vx.clamp(-MAX_THROW, MAX_THROW);
        self.vy = vy.clamp(-MAX_THROW, MAX_THROW);
        self.flight = Flight::Tumble;
        self.plan_spin(self.vx * ROLL);
        self.act = Act::Idle { left: 2.0 };
        self.touch();
    }

    /// Her ekran karesinde güncellenmesi gerekiyor mu, yoksa seyrek güncelleme yeter mi?
    pub fn is_lively(&self) -> bool {
        self.dragging
            || self.entrance.is_some()
            || self.contact.is_some()
            || (self.flex, self.flex_v, self.tilt, self.spin) != (0.0, 0.0, 0.0, 0.0)
            || !self.bits.is_empty()
            || self.stun > 0.0
            || self.trick.is_some()
            || (self.leaving && !self.gone)
            || self.airborne()
            || self.vx.abs() > 1.0
            || self.wave_left > 0.0
            || matches!(self.act, Act::Walk { .. })
            || (self.controlled && self.keys != Keys::default())
    }

    pub fn step(&mut self, dt: f64) {
        self.clock += dt;
        self.wave_left = (self.wave_left - dt).max(0.0);
        self.happy_left = (self.happy_left - dt).max(0.0);
        self.blink_in -= dt;
        if self.blink_in < -0.14 {
            self.blink_in = 2.0 + fastrand::f64() * 4.0;
        }
        if !self.placed || self.screens.is_empty() {
            return;
        }
        self.stun = (self.stun - dt).max(0.0);
        self.jump_wish = (self.jump_wish - dt).max(0.0);
        self.next_bit -= dt;
        self.move_bits(dt);
        if let Some(e) = &mut self.entrance {
            e.clock += dt;
            let e = *e;
            if e.since_burst().is_some_and(|t| t > SETTLE) {
                self.entrance = None;
            } else if e.burst.is_none() {
                if e.clock < BURST {
                    self.bury();
                    if e.is_heaving() && self.next_bit <= 0.0 {
                        self.next_bit = 0.05;
                        self.spray(1, 0.45);
                    }
                    return;
                }
                self.burst();
            }
        }
        if self.dragging {
            self.dangle(dt);
            return;
        }
        if self.gone {
            return;
        }
        if let Some(t) = &mut self.trick {
            let before = t.key().lift;
            let goes_on = t.step(dt);
            // Numaradaki zıplamaların inişinde de gövde esner.
            if before > 0.0 && t.key().lift == 0.0 {
                self.flex_v -= 7.0;
            }
            if !goes_on {
                self.trick = None;
                self.gone = self.leaving;
            }
        }

        let want = if self.leaving {
            // Vedadan önce durur ve yere iner.
            let is_still = !self.is_arriving() && self.vx == 0.0 && self.tilt.abs() < 3.0;
            if self.trick.is_none() && !self.gone && is_still {
                self.trick = Some(Player::new(FAREWELL));
            }
            0.0
        } else if self.trick.is_some() || self.stun > 0.0 {
            0.0
        } else if self.controlled {
            self.control_speed()
        } else {
            self.free_speed(dt)
        };

        if self.jump_wish > 0.0 && !self.is_arriving() && self.stun == 0.0 {
            self.jump();
        }
        if self.airborne() {
            self.fly(want, dt);
        } else {
            self.run_on_ground(want, dt);
        }
        self.x += self.vx * dt;
        self.meet_walls();
        self.flex_body(dt);

        if self.airborne() {
            self.walk_phase = 0.0;
        } else {
            self.walk_phase += self.vx.abs() * dt / 14.0;
        }
        self.look = if self.vx > 8.0 {
            1
        } else if self.vx < -8.0 {
            -1
        } else {
            0
        };
    }

    fn fly(&mut self, want: f64, dt: f64) {
        // Havada yalnızca klavye yön verir, fırlatma hızı korunur.
        if self.controlled && want != 0.0 {
            self.vx += (want - self.vx) * (dt * 6.0).min(1.0);
        } else {
            self.vx -= self.vx * 0.3 * dt;
        }
        self.vy -= GRAVITY * dt;
        self.y += self.vy * dt;
        if self.flight == Flight::Steady {
            // Yükselirken arkaya, düşerken öne eğilir.
            let lean = -12.0 * (self.vx / RUN_SPEED) * (self.vy / JUMP_SPEED);
            self.lean_to(lean.clamp(-14.0, 14.0), 12.0, 0.8, dt);
        } else {
            self.tilt += self.spin * dt;
        }

        let ceiling = self.ceiling();
        if self.y > ceiling {
            self.y = ceiling;
            if self.vy > 0.0 {
                let speed = std::mem::take(&mut self.vy);
                self.hit(Side::Ceiling, speed, speed * 0.3);
            }
        }
        if self.y <= 0.0 {
            self.land();
        }
    }

    fn land(&mut self) {
        let speed = -std::mem::take(&mut self.vy);
        self.y = 0.0;
        self.tilt = upright(self.tilt);
        self.can_shorten = false;
        // Yere değince dönüşü büyük ölçüde durur, kalanı onu biraz sallar.
        self.spin *= 0.25;
        if speed > 450.0 {
            self.kick_dust((speed / 180.0) as usize, 0.0);
        }
        let out = speed * 0.42;
        if self.flight == Flight::Tumble && out > 110.0 {
            // Her sekişte yere sürtünüp yavaşlar.
            self.vx *= 0.8;
            self.hit(Side::Floor, speed, out);
            return;
        }
        self.squeeze(Side::Floor, speed);
        if self.flight == Flight::Flip {
            // Kumdan çıktı: silkelenip selam verir.
            self.spin += 260.0;
            self.spray(6, 0.5);
            self.wave_left = 1.3;
            self.happy_left = 1.8;
            self.flight = Flight::Steady;
        }
    }

    fn run_on_ground(&mut self, want: f64, dt: f64) {
        self.vy = 0.0;
        if self.flight == Flight::Tumble && (want != 0.0 || self.vx.abs() < 20.0) {
            self.flight = Flight::Steady;
        }
        let is_sliding = self.flight == Flight::Tumble || self.stun > 0.0;
        self.vx = approach(self.vx, want, dt * if is_sliding { SLIDE } else { GRIP });

        let speed = self.vx.abs();
        let is_braking = speed > 180.0 && want * self.vx <= 0.0;
        if is_braking && self.next_bit <= 0.0 {
            self.next_bit = 0.045;
            self.kick_dust(1, self.vx.signum());
        }
        // Koşarken öne, frenlerken arkaya yaslanır. Yavaş yürürken dimdiktir.
        let lean = match () {
            _ if is_braking => -11.0 * (self.vx / RUN_SPEED).clamp(-1.0, 1.0),
            _ if speed > 150.0 => 6.0 * self.vx / RUN_SPEED,
            _ => 0.0,
        };
        self.lean_to(lean, 20.0, 0.35, dt);
    }

    fn meet_walls(&mut self) {
        let (min, max) = (self.min_x(), self.max_x());
        let side = match self.x {
            x if x < min => Side::Left,
            x if x > max => Side::Right,
            _ => return,
        };
        self.x = self.x.clamp(min, max);
        let speed = if side == Side::Left { -self.vx } else { self.vx };
        if speed <= 0.0 {
            return;
        }
        self.vx = 0.0;
        if self.flight == Flight::Tumble && speed > 150.0 {
            self.hit(side, speed, speed * 0.5);
        } else if speed > BONK {
            // Koşarken tosladı: geri teper ve ayakları yerden kesilir.
            self.stun = 0.4;
            self.hit(side, speed, speed * 0.35);
            self.vy = self.vy.max(speed * 0.35);
        }
    }

    /// Bir yüzeye çarptı: sıkışır, yay açılınca `out` hızıyla geri döner.
    fn hit(&mut self, side: Side, speed: f64, out: f64) {
        // Köşede iki yüzeye birden çarpabilir.
        self.part();
        self.squeeze(side, speed);
        self.contact = Some(Contact { side, out, is_jump: false });
        if speed > OUCH {
            self.stun = self.stun.max(0.35);
        }
        match side {
            Side::Left | Side::Right if speed > 300.0 => {
                let way = if side == Side::Left { -1.0 } else { 1.0 };
                for _ in 0..(speed / 250.0) as usize {
                    self.add_bit(Bit {
                        x: self.x + way * self.half_w,
                        y: self.y + self.height * fastrand::f64(),
                        vx: -way * (40.0 + 120.0 * fastrand::f64()),
                        vy: 160.0 * (fastrand::f64() - 0.3),
                        ..DUST
                    });
                }
            }
            _ => {}
        }
    }

    /// Çarpma hızına göre gövdeyi ezer; çok hızlı çarpsa da tamamen yassılmaz.
    fn squeeze(&mut self, side: Side, speed: f64) {
        let depth = 0.5 * (1.0 - (-speed / 900.0).exp());
        self.flex_v = side.push() * depth * FLEX_RATE / 0.7;
    }

    /// Dayandığı yüzeyden ayrılır.
    fn part(&mut self) {
        let Some(c) = self.contact.take() else { return };
        match c.side {
            Side::Floor => self.vy = c.out,
            Side::Ceiling => self.vy = -c.out,
            Side::Left => self.vx = c.out,
            Side::Right => self.vx = -c.out,
        }
        if self.flight == Flight::Tumble {
            self.plan_spin(self.vx * ROLL);
        }
    }

    /// Gövdenin yayını ilerletir. Yay açılınca dayandığı yüzeyden ayrılır.
    fn flex_body(&mut self, dt: f64) {
        // Hızla yükselirken ve düşerken biraz uzar.
        let is_free = self.airborne() && self.contact.is_none();
        let rest = match self.flight {
            Flight::Steady if is_free => (self.vy.abs() / 9000.0).min(0.1),
            _ => 0.0,
        };
        (self.flex, self.flex_v) =
            spring(self.flex, self.flex_v, rest, FLEX_RATE, FLEX_DAMPING, dt);
        if rest == 0.0 && self.flex.abs() < 0.004 && self.flex_v.abs() < 0.1 {
            (self.flex, self.flex_v) = (0.0, 0.0);
        }
        if let Some(c) = self.contact {
            let push = c.side.push();
            if self.flex * push <= 0.0 && self.flex_v * push <= 0.0 {
                self.part();
            }
        }
    }

    fn lean_to(&mut self, angle: f64, rate: f64, damping: f64, dt: f64) {
        (self.tilt, self.spin) = spring(self.tilt, self.spin, angle, rate, damping, dt);
        if angle == 0.0 && self.tilt.abs() < 0.2 && self.spin.abs() < 3.0 {
            (self.tilt, self.spin) = (0.0, 0.0);
        }
    }

    /// Elden sarkar: el hızlanınca geride kalır, durunca sarkaç gibi sallanır.
    fn dangle(&mut self, dt: f64) {
        let spot = (self.x, self.y);
        let part = (dt * 14.0).min(1.0);
        self.hand.0 += ((spot.0 - self.last_spot.0) / dt - self.hand.0) * part;
        self.hand.1 += ((spot.1 - self.last_spot.1) / dt - self.hand.1) * part;
        self.last_spot = spot;
        self.lean_to((self.hand.0 * 0.035).clamp(-42.0, 42.0), 11.0, 0.22, dt);
        let pull = (self.hand.1 / 9000.0).clamp(-0.1, 0.14);
        (self.flex, self.flex_v) = spring(self.flex, self.flex_v, 0.05 + pull, 22.0, 0.3, dt);
    }

    /// Yere inmesine kalan süre.
    fn air_time(&self) -> f64 {
        (self.vy + (self.vy * self.vy + 2.0 * GRAVITY * self.y.max(0.0)).sqrt()) / GRAVITY
    }

    /// Dönüş hızını, istenene en yakın ve ayaklarının üstüne indirecek değere ayarlar.
    fn plan_spin(&mut self, wanted: f64) {
        let time = self.air_time();
        if time < 0.05 {
            return;
        }
        let goal = ((self.tilt + wanted * time) / 360.0).round() * 360.0;
        // Hızı aşacaksa birkaç tur eksik atar.
        let extra = ((goal - self.tilt).abs() - MAX_SPIN * time).max(0.0);
        let goal = goal - (extra / 360.0).ceil() * 360.0 * (goal - self.tilt).signum();
        self.spin = (goal - self.tilt) / time;
    }

    fn add_bit(&mut self, bit: Bit) {
        if self.bits.len() == MAX_BITS {
            self.bits.remove(0);
        }
        self.bits.push(bit);
    }

    /// Ayaklarının dibinden toz kalkar. `way` 0 ise iki yana, değilse o yöne.
    fn kick_dust(&mut self, count: usize, way: f64) {
        for i in 0..count.min(10) {
            let to = if way != 0.0 { way } else { [-1.0, 1.0][i % 2] };
            let speed = if way != 0.0 { 60.0 } else { 90.0 + 190.0 * fastrand::f64() };
            self.add_bit(Bit {
                x: self.x + to * self.half_w * (0.55 + 0.35 * fastrand::f64()),
                y: 2.0,
                vx: to * speed,
                vy: 30.0 + 70.0 * fastrand::f64(),
                life: 0.3 + 0.25 * fastrand::f64(),
                size: 0.9 + 0.9 * fastrand::f64(),
                ..DUST
            });
        }
    }

    /// Yengecin çevresinden kum saçılır.
    fn spray(&mut self, count: usize, power: f64) {
        // Büyük yengecin kumu da uzağa gider.
        let power = power * (self.height / 50.0).sqrt();
        for _ in 0..count {
            let side = fastrand::f64() * 2.0 - 1.0;
            self.add_bit(Bit {
                x: self.x + side * self.half_w,
                y: self.height * 0.2,
                vx: side * 330.0 * power,
                vy: (380.0 + 420.0 * fastrand::f64()) * power,
                age: 0.0,
                life: 1.2,
                size: 0.6 + 0.8 * fastrand::f64(),
                sand: true,
            });
        }
    }

    fn move_bits(&mut self, dt: f64) {
        for b in &mut self.bits {
            b.age += dt;
            if b.sand {
                b.vy -= GRAVITY * 0.8 * dt;
            } else {
                // Toz havada hemen yavaşlar.
                b.vx -= b.vx * (4.0 * dt).min(1.0);
                b.vy -= b.vy * (4.0 * dt).min(1.0);
            }
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        self.bits.retain(|b| b.age < b.life && b.y >= 0.0);
    }

    fn control_speed(&self) -> f64 {
        let dir = self.keys.right as i8 - self.keys.left as i8;
        let speed = if self.keys.run { RUN_SPEED } else { CONTROL_SPEED };
        if self.keys.down { 0.0 } else { dir as f64 * speed }
    }

    fn free_speed(&mut self, dt: f64) -> f64 {
        if self.busy || self.held {
            if !matches!(self.act, Act::Idle { .. }) {
                self.act = Act::Idle { left: 3.0 };
            }
            return 0.0;
        }
        match self.act {
            Act::Idle { left } if left > 0.0 => {
                self.act = Act::Idle { left: left - dt };
                0.0
            }
            Act::Idle { .. } => {
                self.choose_next();
                0.0
            }
            Act::Walk { target, speed, nap } => {
                let gap = target - self.x;
                if gap.abs() < 1.5 {
                    self.act = match nap {
                        Some(left) => Act::Sleep { left },
                        None => Act::Idle { left: 4.0 + fastrand::f64() * 10.0 },
                    };
                    0.0
                } else {
                    // Yaklaşınca yavaşlar, hedefi aşmaz.
                    gap.signum() * speed.min(gap.abs() * 6.0)
                }
            }
            Act::Sleep { left } => {
                self.act = if left > 0.0 {
                    Act::Sleep { left: left - dt }
                } else {
                    self.last_touch = self.clock;
                    Act::Idle { left: 2.0 }
                };
                0.0
            }
        }
    }

    fn choose_next(&mut self) {
        let sleepy = self.habits.sleep_after.is_some_and(|s| self.clock - self.last_touch > s);
        let roll = fastrand::f64();
        if sleepy && roll < 0.4 {
            self.go_to_bed(self.habits.walk_speed, 60.0 + fastrand::f64() * 120.0);
        } else if roll < 0.75 && self.habits.wander {
            // Arada bir uzun yola çıkar, öbür ekranlara da böyle gider.
            if self.screens.len() > 1 && fastrand::f64() < 0.3 {
                let (min, max) = (self.min_x(), self.max_x());
                let target = min + fastrand::f64() * (max - min);
                self.act = Act::Walk { target, speed: self.habits.walk_speed * 1.6, nap: None };
                return;
            }
            let dist = 100.0 + fastrand::f64() * 400.0;
            let dir = if fastrand::bool() { 1.0 } else { -1.0 };
            // Duvara yakınsa öbür yöne döner.
            let mut target = self.x + dir * dist;
            if target < self.min_x() || target > self.max_x() {
                target = self.x - dir * dist;
            }
            let target = target.clamp(self.min_x(), self.max_x());
            self.act = Act::Walk { target, speed: self.habits.walk_speed, nap: None };
        } else {
            self.act = Act::Idle { left: 3.0 + fastrand::f64() * 6.0 };
            if roll < 0.75 {
                // Gezmesi kapalı, yerinde bekler.
            } else if roll < 0.85 {
                self.push_off(JUMP_SPEED * 0.5);
            } else {
                self.trick = Some(Player::new(Trick::random().keys()));
            }
        }
    }

    /// Numara karesinin duruşu.
    fn trick_pose(&self, player: &Player) -> Pose {
        let k = player.key();
        let shape = match k.body {
            Body::Turn(n) => Shape::Turned(n),
            Body::Crouch => Shape::Squashed,
            Body::Gone => Shape::Gone,
            _ => Shape::Front,
        };
        Pose {
            shape,
            lift: (k.lift * 10.0).round() as i16,
            look: k.look,
            eyes: k.eyes,
            legs: match k.body {
                Body::LeftFoot => [2, 2, 0, 0],
                Body::RightFoot => [0, 0, 2, 2],
                _ => [2; 4],
            },
            arms: match k.body {
                Body::ArmsUp => [2, 2],
                Body::Wave(high) => [0, if high { 3 } else { 1 }],
                _ => [0, 0],
            },
            drop: 0,
            emote: if k.dust {
                Emote::Dust
            } else if k.body == Body::Gone && k.lift == 0.0 {
                Emote::Puff
            } else {
                Emote::None
            },
            ..PLAIN
        }
    }

    pub fn pose(&self) -> Pose {
        let cell = self.height / 10.0;
        let mut p = if self.is_buried() { self.buried_pose() } else { self.stance() };

        // Eğilince köşesi yerin altına girmesin, kendi köşesinin üstünde yükselsin.
        let (sin, cos) = self.tilt.to_radians().sin_cos();
        let corner = 6.5 * sin.abs() + 5.0 * cos.abs() - 5.0;
        let mut lift = p.lift as f64 / 10.0 + (corner - self.y / cell).max(0.0);
        if let Some(e) = self.entrance {
            lift += e.depth();
            // Kum itilirken titrer.
            let is_aside = e.is_heaving() && (e.clock * 12.0).fract() < 0.5;
            let shake = if is_aside { 0.3 * cell } else { 0.0 };
            let x = e.burst.map_or(self.x, |(_, x)| x) + shake - self.x;
            p.mound = Some(Mound {
                x: x.round() as i16,
                y: -self.y.round() as i16,
                height: (100.0 * e.mound()).round() as u8,
            });
        }
        p.lift = (lift * 10.0).round() as i16;
        p.turn = (upright(self.tilt) * 10.0).round() as i16;
        p.flex = (self.flex * 1000.0).round() as i16;
        p.anchor = (
            match self.contact.map(|c| c.side) {
                Some(Side::Left) => -1,
                Some(Side::Right) => 1,
                _ => 0,
            },
            match self.contact.map(|c| c.side) {
                Some(Side::Ceiling) => -1,
                _ => !self.airborne() as i8,
            },
        );
        for (speck, b) in p.specks.iter_mut().zip(&self.bits) {
            // Toz dağılırken, kum yere düşerken küçülür.
            let left = 1.0 - (b.age / b.life).powi(if b.sand { 4 } else { 1 });
            *speck = Speck {
                x: (b.x - self.x).round() as i16,
                y: (b.y - self.y).round() as i16,
                size: (b.size * left * 10.0).round() as u8,
                sand: b.sand,
            };
        }
        p
    }

    /// Kumdan yalnızca gözleri çıkmışken etrafa bakar.
    fn buried_pose(&self) -> Pose {
        let t = self.entrance.map_or(0.0, |e| e.clock - PEEK);
        let (eyes, look) = match t {
            t if t < 0.35 => (Eyes::Closed, 0),
            t if t < 0.55 => (Eyes::Open, 0),
            t if t < 0.9 => (Eyes::Open, -1),
            t if t < 1.25 => (Eyes::Open, 1),
            t if t < 1.33 => (Eyes::Closed, 0),
            t if t < DUCK - PEEK => (Eyes::Open, 0),
            _ => (Eyes::Happy, 0),
        };
        Pose { eyes, look, ..PLAIN }
    }

    /// Giriş dışındaki duruşu.
    fn stance(&self) -> Pose {
        // Havadayken yere iniş karesi (sekince) gösterilmez.
        if let Some(p) = self.trick.as_ref().filter(|_| !self.airborne()) {
            return self.trick_pose(p);
        }
        let tick = |hz: f64, n: u64| (self.clock * hz) as u64 % n;
        let asleep = self.is_asleep() && !self.busy;
        let crouch = self.controlled && self.keys.down && !self.airborne();

        let typing = self.busy && self.work == Work::Computer && !self.airborne() && !self.dragging;

        // Yere çarpınca ve zıplamadan önce bacakları bükülür.
        let bent = self.flex < -0.12 && !self.airborne() && !self.dragging;

        let legs = if asleep || crouch || typing || bent {
            [1; 4]
        } else if self.dragging {
            if tick(8.0, 2) == 0 { [2, 1, 2, 1] } else { [1, 2, 1, 2] }
        } else if self.airborne() {
            // Tepede bacaklarını toplar, inerken yere uzatır.
            if self.vy.abs() < 350.0 { [1, 2, 2, 1] } else { [2; 4] }
        } else if self.busy && self.work == Work::File {
            // Kâğıdı yerinde adımlayarak taşır.
            if tick(4.0, 2) == 0 { [2, 0, 2, 0] } else { [0, 2, 0, 2] }
        } else if self.vx.abs() > 8.0 {
            match self.walk_phase as u64 % 4 {
                0 => [1, 2, 1, 2],
                2 => [2, 1, 2, 1],
                _ => [2; 4],
            }
        } else {
            [2; 4]
        };

        let arms = if self.dragging || (self.airborne() && self.vy < -150.0) {
            [2, 2]
        } else if self.airborne() && self.vy < 250.0 {
            [1, 1]
        } else if self.contact.is_some_and(|c| c.is_jump) {
            [-1, -1]
        } else if self.wave_left > 0.0 {
            if tick(8.0, 2) == 0 { [0, 3] } else { [0, 2] }
        } else if self.busy {
            match self.work {
                Work::Think if tick(4.0, 2) == 0 => [1, 0],
                Work::Think => [0, 1],
                Work::File => [0, tick(4.0, 2) as i8],
                // Sırayla tuşlara basar.
                Work::Computer if tick(8.0, 2) == 0 => [1, 0],
                Work::Computer => [0, 1],
            }
        } else {
            [0, 0]
        };

        let eyes = if self.stun > 0.0 {
            Eyes::Ouch
        } else if asleep || self.blink_in < 0.0 {
            Eyes::Closed
        } else if self.happy_left > 0.0 {
            Eyes::Happy
        } else {
            Eyes::Open
        };

        let emote = if self.busy {
            match self.work {
                Work::Think => Emote::Dots(tick(2.5, 4) as u8),
                Work::File => Emote::Paper(tick(4.0, 2) == 1),
                Work::Computer if typing => Emote::Laptop(tick(10.0, 24) as u8),
                Work::Computer => Emote::None,
            }
        } else if asleep {
            Emote::Zzz(tick(1.0, 3) as u8)
        } else if self.controlled {
            Emote::Arrow(tick(2.0, 2) == 0)
        } else {
            Emote::None
        };

        Pose {
            shape: if self.gone { Shape::Gone } else { Shape::Front },
            lift: 0,
            // Ekrandaki satırları okur.
            look: if typing { [-1, 0, 1, 0][tick(2.5, 4) as usize] } else { self.look },
            eyes,
            legs,
            arms,
            drop: (asleep || crouch || typing || bent) as i8,
            emote,
            ..PLAIN
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 60.0;
    const HABITS: Habits =
        Habits { wander: true, walk_speed: 70.0, sleep_after: Some(180.0) };

    fn landed() -> Crab {
        let mut c = Crab::new(85.0, 50.0, HABITS);
        c.set_screens(vec![(1920.0, 1000.0)]);
        c.drop_at(1440.0);
        c.set_held(true);
        run(&mut c, 5.0);
        c.set_held(false);
        assert_eq!(c.y, 0.0);
        c
    }

    fn run(c: &mut Crab, secs: f64) {
        for _ in 0..(secs / DT) as usize {
            c.step(DT);
        }
    }

    #[test]
    fn falls_to_the_ground_and_settles() {
        let c = landed();
        assert!(!c.airborne());
    }

    #[test]
    fn keyboard_moves_runs_and_stops() {
        let mut c = landed();
        c.set_controlled(true);
        let x0 = c.x;
        c.set_keys(Keys { left: true, ..Default::default() });
        run(&mut c, 1.0);
        let walked = x0 - c.x;
        assert!(walked > 200.0, "{walked}");
        assert_eq!(c.pose().look, -1);
        c.set_keys(Keys { right: true, run: true, ..Default::default() });
        let x1 = c.x;
        run(&mut c, 1.0);
        assert!(c.x - x1 > walked);
        c.set_keys(Keys::default());
        run(&mut c, 1.0);
        let x2 = c.x;
        run(&mut c, 20.0);
        assert_eq!(c.x, x2, "kontrol modunda kendi kendine gezmemeli");
        assert!(!c.is_lively());
    }

    #[test]
    fn jump_only_from_ground() {
        let mut c = landed();
        c.set_controlled(true);
        c.jump();
        run(&mut c, 0.2);
        let vy = c.vy;
        assert!(c.y > 50.0);
        c.jump();
        assert_eq!(c.vy, vy);
        run(&mut c, 2.0);
        assert_eq!(c.y, 0.0);
    }

    #[test]
    fn stays_on_screen_whatever_happens() {
        let mut c = landed();
        for i in 0..200 {
            c.drag_start();
            c.drag_to(fastrand::f64() * 4000.0 - 1000.0, fastrand::f64() * 3000.0 - 1000.0);
            c.drag_end(fastrand::f64() * 20000.0 - 10000.0, fastrand::f64() * 20000.0 - 10000.0);
            for _ in 0..120 {
                c.step(DT);
                assert!(c.x >= c.min_x() && c.x <= c.max_x(), "{i}: x={}", c.x);
                assert!(c.y >= 0.0 && c.y <= 950.0, "{i}: y={}", c.y);
            }
        }
        // Daha küçük bir ekrana geçince de içeride kalmalı.
        c.set_screens(vec![(800.0, 600.0)]);
        assert!(c.x <= c.max_x());
    }

    #[test]
    fn wanders_when_free_but_not_when_held_or_busy() {
        let mut c = landed();
        let x0 = c.x;
        c.set_busy(true);
        run(&mut c, 60.0);
        assert_eq!(c.x, x0);
        assert!(matches!(c.pose().emote, Emote::Dots(_)));
        c.set_busy(false);
        c.set_held(true);
        run(&mut c, 60.0);
        assert_eq!(c.x, x0);
        c.set_held(false);
        run(&mut c, 170.0);
        assert_ne!(c.x, x0);
    }

    #[test]
    fn falls_asleep_when_ignored_and_wakes_on_touch() {
        let mut c = landed();
        let mut slept = false;
        for _ in 0..(3600.0 / DT) as usize {
            c.step(DT);
            if c.is_asleep() {
                slept = true;
                break;
            }
        }
        assert!(slept);
        c.touch();
        assert!(!c.is_asleep());
    }

    fn two_screens() -> Crab {
        let mut c = landed();
        c.set_screens(vec![(1920.0, 1000.0), (1706.0, 900.0)]);
        c
    }

    #[test]
    fn keyboard_walks_across_screens_and_stops_at_the_outer_edges() {
        let mut c = two_screens();
        assert_eq!(c.locate(), (0, 1440.0));
        c.set_controlled(true);
        c.set_keys(Keys { right: true, ..Default::default() });
        let mut last = c.x;
        while c.locate().0 == 0 {
            c.step(DT);
            assert!(c.x > last, "sınırda takılmamalı");
            last = c.x;
        }
        run(&mut c, 15.0);
        assert_eq!(c.x, 1920.0 + 1706.0 - 42.5);
        c.set_keys(Keys { left: true, ..Default::default() });
        run(&mut c, 20.0);
        assert_eq!((c.locate().0, c.x), (0, 42.5));
    }

    #[test]
    fn walks_to_the_other_screen_on_request() {
        let mut c = two_screens();
        c.go_to(c.offset(1) + 853.0);
        // Varınca en az 4 saniye bekler, sonra yeniden gezebilir.
        run(&mut c, 8.0);
        let (screen, x) = c.locate();
        assert_eq!(screen, 1);
        assert!((x - 853.0).abs() < 15.0, "{x}");
    }

    #[test]
    fn visits_every_screen_when_free() {
        let mut c = two_screens();
        let mut seen = [0; 2];
        for _ in 0..(3600.0 / DT) as usize {
            c.step(DT);
            seen[c.locate().0] += 1;
        }
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    }

    /// Uykuya dalana kadar ilerletir, sonra durulması için biraz daha bekler.
    fn until_asleep(c: &mut Crab) {
        for _ in 0..(3600.0 / DT) as usize {
            c.step(DT);
            if c.is_asleep() {
                run(c, 1.0);
                return;
            }
        }
        panic!("uyumadı");
    }

    #[test]
    fn sleeps_in_the_right_corner_of_its_screen() {
        for _ in 0..20 {
            let mut c = two_screens();
            until_asleep(&mut c);
            let (screen, x) = c.locate();
            let width = c.screens[screen].0;
            assert!((x - (width - 43.5)).abs() < 3.5, "{screen}: {x}");
        }
    }

    #[test]
    fn sleeps_in_the_chosen_bed_even_on_the_other_screen() {
        let mut c = two_screens();
        c.set_bed(Some(2500.0));
        c.sleep();
        assert!(!c.is_asleep(), "önce yatağına yürümeli");
        until_asleep(&mut c);
        assert!((c.x - 2500.0).abs() < 3.5, "{}", c.x);
        // Zaten yatağındaysa olduğu yerde uyur.
        c.touch();
        c.sleep();
        assert!(c.is_asleep());
    }

    #[test]
    fn habits_can_be_turned_off() {
        let mut c = landed();
        c.configure(85.0, 50.0, Habits { wander: false, sleep_after: None, ..HABITS });
        let x = c.x;
        for _ in 0..(3600.0 / DT) as usize {
            c.step(DT);
            assert!(c.x == x && !c.is_asleep());
        }
    }

    #[test]
    fn closing_the_menu_does_not_wake_it() {
        let mut c = landed();
        c.set_bed(Some(c.x));
        c.set_held(true);
        c.sleep();
        c.set_held(false);
        run(&mut c, 2.0);
        assert!(c.is_asleep());
    }

    #[test]
    fn ceiling_follows_the_screen_under_the_crab() {
        let mut c = two_screens();
        c.drag_start();
        c.drag_to(100.0, 5000.0);
        assert_eq!(c.y, 950.0);
        c.drag_to(2500.0, 5000.0);
        assert_eq!(c.y, 850.0);
    }

    #[test]
    fn invisible_until_placed() {
        let mut c = Crab::new(85.0, 50.0, HABITS);
        c.set_screens(vec![(1920.0, 1000.0)]);
        run(&mut c, 5.0);
        assert!(!c.is_placed() && !c.is_lively());
    }

    #[test]
    fn tricks_play_in_place_and_end() {
        for t in Trick::ALL {
            let mut c = landed();
            c.set_held(true);
            let x = c.x;
            c.play(t);
            assert!(c.is_lively());
            run(&mut c, 3.0);
            assert!(c.trick.is_none() && !c.is_lively(), "{t:?}");
            assert_eq!((c.x, c.y, c.pose().lift), (x, 0.0, 0));
        }
    }

    #[test]
    fn tricks_give_way_to_the_user_and_to_work() {
        let mut c = landed();
        c.play(Trick::Spin);
        c.drag_start();
        assert!(c.trick.is_none());
        c.drag_end(0.0, 0.0);
        run(&mut c, 1.0);
        c.play(Trick::Spin);
        c.set_busy(true);
        assert!(c.trick.is_none());
        c.play(Trick::Spin);
        assert!(c.trick.is_none(), "çalışırken numara yapmaz");
    }

    #[test]
    fn shows_what_the_ai_is_doing() {
        let mut c = landed();
        c.set_busy(true);
        assert!(matches!(c.pose().emote, Emote::Dots(_)));
        c.set_work(Work::Computer);
        assert!(matches!(c.pose().emote, Emote::Laptop(_)));
        c.set_work(Work::File);
        assert!(matches!(c.pose().emote, Emote::Paper(_)));
        // Yeni soru yine düşünerek başlar.
        c.set_busy(false);
        assert_eq!(c.pose().emote, Emote::None);
        c.set_busy(true);
        assert!(matches!(c.pose().emote, Emote::Dots(_)));
    }

    fn entering() -> Crab {
        let mut c = Crab::new(85.0, 50.0, HABITS);
        c.set_screens(vec![(1920.0, 1000.0), (1706.0, 900.0)]);
        c.enter(1);
        c
    }

    #[test]
    fn digs_itself_out_of_the_sand() {
        let mut c = entering();
        assert!(c.pose().lift <= -100, "kumun altında başlar");
        let (mut peeked, mut top, mut last) = (false, 0.0_f64, c.pose().lift);
        while c.is_arriving() {
            assert!(c.is_lively());
            let p = c.pose();
            if c.is_buried() {
                assert_eq!((c.x, c.y), (1920.0 + 853.0, 0.0));
                assert!((p.lift - last).abs() < 30, "sıçramadan çıkar");
                peeked |= p.look != 0 && (-35..-20).contains(&p.lift);
            }
            (last, top) = (p.lift, top.max(c.y));
            c.step(DT);
        }
        assert!(peeked && top > 150.0, "{top}");
        assert!(c.wave_left > 0.0 && c.tilt.abs() < 15.0, "{}", c.tilt);
        c.set_held(true);
        run(&mut c, 3.0);
        assert!(!c.is_lively());
        assert_eq!(c.pose(), Pose { eyes: c.pose().eyes, ..PLAIN });
    }

    #[test]
    fn touching_it_cuts_the_entrance_short() {
        for secs in [0.1, 1.0, 2.0] {
            let mut c = entering();
            run(&mut c, secs);
            // Sohbet açılmış gibi: inince kendi başına gezip zıplamasın.
            c.set_held(true);
            assert!(!c.is_buried());
            run(&mut c, 3.5);
            assert!(!c.is_arriving() && c.pose().mound.is_none(), "{secs}");
        }
        let mut c = entering();
        run(&mut c, 2.0);
        c.leave();
        run(&mut c, 8.0);
        assert!(c.is_gone());
    }

    #[test]
    fn losing_the_screen_while_entering_is_survivable() {
        let mut c = entering();
        run(&mut c, 1.5);
        c.set_screens(vec![(800.0, 600.0)]);
        c.set_held(true);
        run(&mut c, 4.0);
        assert!(!c.is_arriving() && c.x <= c.max_x());
    }

    #[test]
    fn crouches_before_it_jumps_and_absorbs_the_landing() {
        let mut c = landed();
        c.set_controlled(true);
        c.jump();
        let (mut secs, mut low) = (0.0, 0);
        while !c.airborne() {
            low = low.min(c.pose().flex);
            c.step(DT);
            secs += DT;
        }
        assert!(low < -100 && (0.04..0.12).contains(&secs), "{low} {secs}");
        while c.airborne() {
            c.step(DT);
        }
        let mut low = 0;
        for _ in 0..12 {
            low = low.min(c.pose().flex);
            c.step(DT);
            assert!(!c.airborne(), "kendi zıplayınca sekmez");
        }
        assert!(low < -150, "{low}");
    }

    fn jump_height(hold: f64) -> f64 {
        let mut c = landed();
        c.set_controlled(true);
        c.jump();
        let mut top = 0.0_f64;
        for i in 0..90 {
            if i as f64 * DT >= hold {
                c.end_jump();
            }
            c.step(DT);
            top = top.max(c.y);
        }
        top
    }

    #[test]
    fn a_short_press_jumps_lower() {
        let (tap, half, full) = (jump_height(0.03), jump_height(0.2), jump_height(1.0));
        assert!(tap > 60.0 && tap < full * 0.7, "{tap} {full}");
        assert!(half > tap && half < full, "{half}");
    }

    #[test]
    fn a_jump_pressed_just_before_landing_is_not_lost() {
        let mut c = landed();
        c.set_controlled(true);
        c.jump();
        run(&mut c, 0.3);
        while c.vy > -700.0 {
            c.step(DT);
        }
        c.jump();
        let mut top = 0.0_f64;
        run(&mut c, 0.1);
        for _ in 0..40 {
            c.step(DT);
            top = top.max(c.y);
        }
        assert!(top > 120.0, "{top}");
        run(&mut c, 2.0);
        assert!(!c.airborne(), "bir kez zıplar");
    }

    #[test]
    fn a_throw_tumbles_bounces_and_ends_on_its_feet() {
        for (vx, vy) in [(900.0, 600.0), (-2200.0, 300.0), (400.0, 2200.0), (0.0, -500.0)] {
            let mut c = landed();
            c.set_held(true);
            c.drag_start();
            c.drag_to(960.0, 500.0);
            c.drag_end(vx, vy);
            let (mut landings, mut was_up, mut secs) = (0, true, 0.0);
            while c.is_lively() {
                c.step(DT);
                if was_up && !c.airborne() {
                    landings += 1;
                    assert!(c.tilt.abs() < 40.0, "{vx}: {}", c.tilt);
                }
                was_up = c.airborne();
                secs += DT;
                assert!(secs < 7.0, "{vx}: durulmadı");
            }
            assert!(landings >= 2, "{vx}: {landings}");
            assert_eq!((c.y, c.pose().turn, c.pose().flex), (0.0, 0, 0));
        }
    }

    #[test]
    fn a_wall_squeezes_it_and_throws_it_back() {
        let mut c = landed();
        c.set_held(true);
        c.drag_start();
        c.drag_to(1700.0, 600.0);
        c.drag_end(1500.0, 300.0);
        let (mut pressed, mut thin) = (0, 0);
        for _ in 0..40 {
            c.step(DT);
            if c.pose().anchor.0 == 1 {
                assert_eq!(c.x, c.max_x());
                pressed += 1;
                thin = thin.max(c.pose().flex);
            }
        }
        assert!((3..12).contains(&pressed) && thin > 200, "{pressed} {thin}");
        assert!(c.vx < -300.0, "{}", c.vx);
    }

    #[test]
    fn running_into_a_wall_bumps_once_and_walking_does_not() {
        for (run_fast, bumps) in [(true, 1), (false, 0)] {
            let mut c = landed();
            c.set_controlled(true);
            c.set_keys(Keys { right: true, run: run_fast, ..Default::default() });
            let (mut seen, mut was) = (0, false);
            for _ in 0..(6.0 / DT) as usize {
                c.step(DT);
                let is_hit = c.contact.is_some_and(|c| c.side == Side::Right);
                seen += (is_hit && !was) as usize;
                was = is_hit;
            }
            assert_eq!((seen, c.x), (bumps, c.max_x()));
        }
    }

    #[test]
    fn dangles_while_dragged() {
        let mut c = landed();
        c.drag_start();
        for i in 0..30 {
            c.drag_to(600.0 + 15.0 * i as f64, 400.0);
            c.step(DT);
        }
        assert!(c.pose().turn > 100, "geride kalır: {}", c.pose().turn);
        let mut swung = 0;
        for _ in 0..60 {
            c.step(DT);
            swung = swung.min(c.pose().turn);
        }
        assert!(swung < -40, "öbür yana sallanır: {swung}");
    }

    #[test]
    fn leaves_from_any_state() {
        let starts: [fn(&mut Crab); 6] = [
            |_| {},
            |c| c.sleep(),
            |c| c.drag_start(),
            |c| c.play(Trick::Peekaboo),
            |c| c.set_busy(true),
            |c| {
                c.drag_start();
                c.drag_to(500.0, 900.0);
                c.drag_end(2000.0, 2000.0);
            },
        ];
        for (i, start) in starts.iter().enumerate() {
            let mut c = landed();
            start(&mut c);
            run(&mut c, 0.1);
            c.leave();
            let mut secs = 0.0;
            while !c.is_gone() {
                assert!(c.is_lively(), "{i}");
                c.step(DT);
                secs += DT;
                assert!(secs < 7.0, "{i}: çıkamadı");
            }
            assert_eq!(c.pose().shape, Shape::Gone);
            // Yeniden çağrılırsa geri düşer.
            c.drop_at(c.x);
            assert!(!c.is_leaving() && c.pose().shape != Shape::Gone);
        }
    }
}
