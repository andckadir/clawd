//! Yengecin davranışı ve fiziği. GTK'dan bağımsızdır, böylece ekransız test edilir.
//! `x` yengecin orta noktası, `y` ise yerden yüksekliğidir (yukarı pozitif, piksel).
//! Ekranlar soldan sağa uç uca eklenir: `x` hepsini kapsayan tek bir şerit üzerindedir.

use crate::anim::{Body, FAREWELL, LANDING, Player, Trick};

const GRAVITY: f64 = 2200.0;
const JUMP_SPEED: f64 = 820.0;
const CONTROL_SPEED: f64 = 260.0;
const RUN_SPEED: f64 = 560.0;
const MAX_THROW: f64 = 2200.0;
const LONG_NAP: f64 = 600.0;
/// Bundan hızlı düşerse yere inince ezilir.
const HARD_LANDING: f64 = 500.0;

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
}

/// Yapay zekâ çalışırken yengecin yaptığı iş.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Work {
    Think,
    /// Dosya okuyor ya da yazıyor: kâğıt taşır.
    File,
    /// Komut ya da başka bir araç çalışıyor: tencere karıştırır.
    Cook,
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
    /// Tencere karıştırıyor: 2,6 saniyelik döngünün onda biri saniyelik adımı.
    Pot(u8),
}

impl Emote {
    /// Simgenin yengecin ortasından yana doğru uzandığı yer (hücre).
    pub fn reach(self) -> i32 {
        match self {
            Emote::Pot(_) => 31,
            Emote::Paper(_) => 17,
            _ => 13,
        }
    }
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
}

/// Ayarlardan gelen huylar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Habits {
    pub wander: bool,
    pub walk_speed: f64,
    /// Kaç saniye ilgilenilmezse uykusu gelir. `None` ise kendiliğinden uyumaz.
    pub sleep_after: Option<f64>,
}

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
        self.x = x;
        self.y = 300.0;
        self.vx = 0.0;
        self.vy = 0.0;
        self.act = Act::Idle { left: 2.0 };
        self.clamp();
    }

    /// Ekran düzeni değişince yengeci aynı ekranda tutmak için kaydırır.
    pub fn shift_to(&mut self, x: f64) {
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
        if self.is_asleep() {
            self.act = Act::Idle { left: 3.0 };
        }
    }

    pub fn wave(&mut self) {
        self.touch();
        self.wave_left = 1.2;
    }

    pub fn jump(&mut self) {
        self.touch();
        if !self.airborne() && !self.dragging && !self.leaving {
            self.trick = None;
            self.vy = JUMP_SPEED;
        }
    }

    /// Yerdeyse durup bir numara yapar.
    pub fn play(&mut self, trick: Trick) {
        self.touch();
        if !self.airborne() && !self.dragging && !self.busy && !self.leaving {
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
        self.vx = 0.0;
        self.vy = 0.0;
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
        self.act = Act::Idle { left: 2.0 };
        self.touch();
    }

    /// Her ekran karesinde güncellenmesi gerekiyor mu, yoksa seyrek güncelleme yeter mi?
    pub fn is_lively(&self) -> bool {
        self.dragging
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
        if !self.placed || self.screens.is_empty() || self.dragging || self.gone {
            return;
        }
        if self.trick.as_mut().is_some_and(|t| !t.step(dt)) {
            self.trick = None;
            self.gone = self.leaving;
        }

        let want = if self.leaving {
            // Vedadan önce durur ve yere iner.
            if self.trick.is_none() && !self.gone && !self.airborne() && self.vx == 0.0 {
                self.trick = Some(Player::new(FAREWELL));
            }
            0.0
        } else if self.trick.is_some() {
            0.0
        } else if self.controlled {
            self.control_speed()
        } else {
            self.free_speed(dt)
        };

        if self.airborne() {
            // Havada yalnızca klavye yön verir, fırlatma hızı korunur.
            if self.controlled && want != 0.0 {
                self.vx += (want - self.vx) * (dt * 6.0).min(1.0);
            }
            self.vy -= GRAVITY * dt;
            self.y += self.vy * dt;
            let ceiling = self.ceiling();
            if self.y > ceiling {
                self.y = ceiling;
                self.vy = self.vy.min(0.0);
            }
            if self.y <= 0.0 {
                self.y = 0.0;
                if self.vy < -HARD_LANDING && self.keys == Keys::default() && !self.leaving {
                    self.trick = Some(Player::new(LANDING));
                }
                self.vy = if self.vy < -900.0 { -self.vy * 0.35 } else { 0.0 };
            }
        } else {
            self.vx += (want - self.vx) * (dt * 14.0).min(1.0);
            if want == 0.0 && self.vx.abs() < 2.0 {
                self.vx = 0.0;
            }
        }

        self.x += self.vx * dt;
        if self.x < self.min_x() || self.x > self.max_x() {
            self.x = self.x.clamp(self.min_x(), self.max_x());
            self.vx = if self.airborne() { -self.vx * 0.5 } else { 0.0 };
        }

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
                self.vy = JUMP_SPEED * 0.45;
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
        }
    }

    pub fn pose(&self) -> Pose {
        // Havadayken yere iniş karesi (sekince) gösterilmez.
        if let Some(p) = self.trick.as_ref().filter(|_| !self.airborne()) {
            return self.trick_pose(p);
        }
        let tick = |hz: f64, n: u64| (self.clock * hz) as u64 % n;
        let asleep = self.is_asleep() && !self.busy;
        let crouch = self.controlled && self.keys.down && !self.airborne();

        let legs = if asleep || crouch {
            [1; 4]
        } else if self.dragging {
            if tick(8.0, 2) == 0 { [2, 1, 2, 1] } else { [1, 2, 1, 2] }
        } else if self.airborne() {
            [1, 2, 2, 1]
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

        let arms = if self.dragging || (self.airborne() && self.vy < 0.0) {
            [2, 2]
        } else if self.wave_left > 0.0 {
            if tick(8.0, 2) == 0 { [0, 3] } else { [0, 2] }
        } else if self.busy {
            match self.work {
                Work::Think if tick(4.0, 2) == 0 => [1, 0],
                Work::Think => [0, 1],
                Work::File => [0, tick(4.0, 2) as i8],
                Work::Cook => [0, 0],
            }
        } else {
            [0, 0]
        };

        let eyes = if asleep || self.blink_in < 0.0 {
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
                Work::Cook => Emote::Pot(tick(10.0, 26) as u8),
            }
        } else if asleep {
            Emote::Zzz(tick(1.0, 3) as u8)
        } else if self.controlled {
            Emote::Arrow(tick(2.0, 2) == 0)
        } else {
            Emote::None
        };

        // Tencereye bakar.
        let cooking = self.busy && self.work == Work::Cook;
        Pose {
            shape: if self.gone { Shape::Gone } else { Shape::Front },
            lift: 0,
            look: if cooking { 1 } else { self.look },
            eyes,
            legs,
            arms,
            drop: (asleep || crouch) as i8,
            emote,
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
        run(&mut c, 10.0);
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
        c.set_work(Work::Cook);
        assert!(matches!(c.pose().emote, Emote::Pot(_)));
        c.set_work(Work::File);
        assert!(matches!(c.pose().emote, Emote::Paper(_)));
        // Yeni soru yine düşünerek başlar.
        c.set_busy(false);
        assert_eq!(c.pose().emote, Emote::None);
        c.set_busy(true);
        assert!(matches!(c.pose().emote, Emote::Dots(_)));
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
