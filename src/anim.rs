//! Numaralar: Claude Code'da terminaldeki maskota tıklayınca oynayan animasyonlar. Kareler ve
//! süreler oradan alındı. Terminalde bir satırlık oynayan zıplamalar burada gerçekten havalanır.

use crate::crab::Eyes;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trick {
    Wink,
    Look,
    Jump,
    Cheer,
    Waddle,
    Boop,
    Sneeze,
    Spin,
    CoinHop,
    Peekaboo,
    Poof,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Body {
    Stand,
    LeftFoot,
    RightFoot,
    ArmsUp,
    /// Tek kol havada; `true` ise daha yukarıda.
    Wave(bool),
    Crouch,
    /// Kendi etrafında dönerken `TURNS` içindeki kare.
    Turn(u8),
    /// Ortada yok, yerinde toz bulutu var.
    Gone,
}

/// Bir kare. Yükseklik bir öncekinden bu karedekine `secs` boyunca kayar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Key {
    pub secs: f64,
    pub body: Body,
    pub eyes: Eyes,
    pub look: i8,
    /// Yerden yükseklik (hücre). Eksi ise yerin altındadır.
    pub lift: f64,
    pub dust: bool,
}

const STAND: Key = Key {
    secs: 0.06,
    body: Body::Stand,
    eyes: Eyes::Open,
    look: 0,
    lift: 0.0,
    dust: false,
};
const BLINK: Key = Key { eyes: Eyes::Closed, ..STAND };
const CROUCH: Key = Key { body: Body::Crouch, ..STAND };
const LAND: Key = Key { dust: true, ..CROUCH };
const CHEER: Key = Key { body: Body::ArmsUp, secs: 0.18, ..STAND };
const LEFT_FOOT: Key = Key { body: Body::LeftFoot, secs: 0.12, ..STAND };
const RIGHT_FOOT: Key = Key { body: Body::RightFoot, secs: 0.12, ..STAND };
const UP_LEFT: Key = Key { eyes: Eyes::Up, look: -1, ..STAND };
const UP_RIGHT: Key = Key { eyes: Eyes::Up, look: 1, ..STAND };
const HAPPY: Key = Key { eyes: Eyes::Happy, secs: 0.12, ..STAND };
const HIDDEN: f64 = -11.0;
const PEEK: f64 = -5.0;

const fn turn(n: u8) -> Key {
    Key { body: Body::Turn(n), ..STAND }
}

const fn wave(high: bool) -> Key {
    Key { body: Body::Wave(high), ..HAPPY }
}

const fn at(lift: f64, key: Key) -> Key {
    Key { lift, ..key }
}

const fn lasting(secs: f64, key: Key) -> Key {
    Key { secs, ..key }
}

/// Veda: el sallar, döne döne sıçrayıp yerin altına düşer, son bir kez bakıp göz kırpar.
pub const FAREWELL: &[Key] = &[
    wave(true),
    wave(false),
    wave(true),
    wave(false),
    wave(true),
    wave(false),
    wave(true),
    lasting(0.12, CROUCH),
    at(4.0, lasting(0.06, CHEER)),
    at(8.0, turn(2)),
    at(11.0, turn(4)),
    at(13.0, turn(6)),
    at(14.0, turn(8)),
    at(14.0, turn(6)),
    at(13.0, turn(4)),
    at(11.0, turn(10)),
    at(8.0, turn(12)),
    at(HIDDEN, lasting(0.2, CHEER)),
    at(HIDDEN, lasting(0.3, STAND)),
    at(PEEK, lasting(0.12, STAND)),
    at(PEEK, lasting(0.25, STAND)),
    at(PEEK, Key { eyes: Eyes::Wink, secs: 0.35, ..STAND }),
    at(PEEK, lasting(0.12, STAND)),
    at(HIDDEN, lasting(0.18, STAND)),
];

impl Trick {
    pub const ALL: [Trick; 11] = [
        Trick::Wink,
        Trick::Look,
        Trick::Jump,
        Trick::Cheer,
        Trick::Waddle,
        Trick::Boop,
        Trick::Sneeze,
        Trick::Spin,
        Trick::CoinHop,
        Trick::Peekaboo,
        Trick::Poof,
    ];

    pub fn random() -> Trick {
        Trick::ALL[fastrand::usize(..Trick::ALL.len())]
    }

    /// Komut satırındaki ad.
    pub fn name(self) -> &'static str {
        match self {
            Trick::Wink => "wink",
            Trick::Look => "look",
            Trick::Jump => "jump",
            Trick::Cheer => "cheer",
            Trick::Waddle => "waddle",
            Trick::Boop => "boop",
            Trick::Sneeze => "sneeze",
            Trick::Spin => "spin",
            Trick::CoinHop => "coin-hop",
            Trick::Peekaboo => "peekaboo",
            Trick::Poof => "poof",
        }
    }

    pub fn named(name: &str) -> Option<Trick> {
        Trick::ALL.into_iter().find(|t| t.name() == name)
    }

    pub fn keys(self) -> &'static [Key] {
        match self {
            Trick::Wink => const { &[Key { eyes: Eyes::Wink, secs: 0.3, ..STAND }] },
            Trick::Look => const { &[lasting(0.3, UP_RIGHT), lasting(0.3, UP_LEFT)] },
            Trick::Jump => {
                // Yarım saniyeden kısa iki sıçrayış; yükseklikler gerçek bir atışınki gibi.
                const {
                    &[
                        lasting(0.08, CROUCH),
                        at(3.0, lasting(0.06, STAND)),
                        at(4.8, lasting(0.06, CHEER)),
                        at(5.4, lasting(0.06, CHEER)),
                        at(4.8, lasting(0.06, CHEER)),
                        at(3.0, lasting(0.06, CHEER)),
                        lasting(0.06, CHEER),
                        lasting(0.1, LAND),
                        at(3.0, lasting(0.06, STAND)),
                        at(4.8, lasting(0.06, CHEER)),
                        at(5.4, lasting(0.06, CHEER)),
                        at(4.8, lasting(0.06, CHEER)),
                        at(3.0, lasting(0.06, CHEER)),
                        lasting(0.06, CHEER),
                        lasting(0.1, LAND),
                        STAND,
                    ]
                }
            }
            Trick::Cheer => const {
                &[
                    lasting(0.12, UP_LEFT),
                    lasting(0.12, UP_RIGHT),
                    lasting(0.12, UP_LEFT),
                    CHEER,
                ]
            },
            Trick::Waddle => const {
                &[
                    LEFT_FOOT,
                    RIGHT_FOOT,
                    LEFT_FOOT,
                    RIGHT_FOOT,
                    LEFT_FOOT,
                    lasting(0.06, RIGHT_FOOT),
                    CHEER,
                ]
            },
            Trick::Boop => const {
                &[
                    Key { eyes: Eyes::Closed, ..CROUCH },
                    Key { eyes: Eyes::Closed, secs: 0.12, ..LAND },
                    lasting(0.26, UP_LEFT),
                    lasting(0.12, STAND),
                    BLINK,
                ]
            },
            Trick::Sneeze => const {
                &[
                    Key { eyes: Eyes::Closed, secs: 0.24, ..CHEER },
                    Key { eyes: Eyes::Closed, secs: 0.12, ..LAND },
                    lasting(0.12, BLINK),
                    lasting(0.12, STAND),
                    BLINK,
                ]
            },
            Trick::Spin => const {
                &[
                    turn(0),
                    turn(1),
                    turn(2),
                    turn(3),
                    turn(4),
                    turn(5),
                    turn(6),
                    turn(7),
                    lasting(0.12, turn(8)),
                    turn(7),
                    turn(6),
                    turn(5),
                    turn(4),
                    turn(9),
                    turn(10),
                    turn(11),
                    turn(12),
                ]
            },
            Trick::CoinHop => const {
                &[
                    lasting(0.12, CROUCH),
                    at(4.0, lasting(0.06, CHEER)),
                    at(7.0, turn(2)),
                    at(9.0, turn(4)),
                    at(10.0, turn(6)),
                    at(10.5, turn(8)),
                    at(10.0, turn(6)),
                    at(9.0, turn(4)),
                    at(7.0, turn(10)),
                    at(3.0, lasting(0.06, CHEER)),
                    CROUCH,
                    LAND,
                ]
            },
            Trick::Peekaboo => const {
                &[
                    at(HIDDEN, lasting(0.15, STAND)),
                    at(HIDDEN, lasting(0.2, STAND)),
                    at(PEEK, STAND),
                    at(PEEK, lasting(0.18, STAND)),
                    at(PEEK, lasting(0.18, UP_RIGHT)),
                    at(PEEK, lasting(0.18, UP_LEFT)),
                    at(PEEK, lasting(0.12, STAND)),
                    STAND,
                    lasting(0.24, CHEER),
                    lasting(0.12, STAND),
                    BLINK,
                ]
            },
            Trick::Poof => const {
                &[
                    lasting(0.06, CROUCH),
                    // Toz dağılana kadar görünmez, o sırada yukarı çıkar.
                    Key { body: Body::Gone, secs: 0.3, ..STAND },
                    at(40.0, Key { body: Body::Gone, secs: 0.01, ..STAND }),
                    at(36.0, lasting(0.1, CHEER)),
                    at(24.0, lasting(0.1, CHEER)),
                    at(0.0, lasting(0.12, CHEER)),
                    CROUCH,
                    LAND,
                    lasting(0.18, STAND),
                    BLINK,
                ]
            },
        }
    }
}

/// Oynamakta olan bir dizi kare.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Player {
    keys: &'static [Key],
    clock: f64,
}

impl Player {
    pub fn new(keys: &'static [Key]) -> Self {
        Player { keys, clock: 0.0 }
    }

    /// Bittiyse `false` döner.
    pub fn step(&mut self, dt: f64) -> bool {
        self.clock += dt;
        self.clock < self.keys.iter().map(|k| k.secs).sum()
    }

    /// Şu anki kare; yüksekliği iki kare arasında hesaplanmıştır.
    pub fn key(&self) -> Key {
        let mut start = 0.0;
        let mut from = 0.0;
        for k in self.keys {
            if self.clock < start + k.secs {
                let part = (self.clock - start) / k.secs;
                return Key { lift: from + (k.lift - from) * part, ..*k };
            }
            start += k.secs;
            from = k.lift;
        }
        self.keys[self.keys.len() - 1]
    }
}

/// Dönüş kareleri. Her satır iki hücre yüksekliğindedir: `#` gövde, `o` göz.
#[rustfmt::skip]
pub const TURNS: [[&str; 5]; 13] = [
    [
        "..#############..",
        "..###o######o##..",
        "#################",
        "..#############..",
        "..#.#.......#.#..",
    ],
    [
        "...###########...",
        "...###o#####o#...",
        "..#############..",
        "...###########...",
        "...#.#.....#.#...",
    ],
    [
        "....#########....",
        "....####o##o#....",
        "....#########....",
        "....#########....",
        "....#.#...#.#....",
    ],
    [
        ".....#######.....",
        ".....#####o#.....",
        ".....#######.....",
        ".....#######.....",
        ".....#.....#.....",
    ],
    [
        "......#####......",
        "......#####......",
        "......#####......",
        "......#####......",
        "......#...#......",
    ],
    [
        ".....#######.....",
        ".....#######.....",
        ".....#######.....",
        ".....#######.....",
        ".....#.....#.....",
    ],
    [
        "....#########....",
        "....#########....",
        "....#########....",
        "....#########....",
        "....#.#...#.#....",
    ],
    [
        "...###########...",
        "...###########...",
        "..#############..",
        "...###########...",
        "...#.#.....#.#...",
    ],
    [
        "..#############..",
        "..#############..",
        "#################",
        "..#############..",
        "..#.#.......#.#..",
    ],
    [
        ".....#######.....",
        ".....#o#####.....",
        ".....#######.....",
        ".....#######.....",
        ".....#.....#.....",
    ],
    [
        "....#########....",
        "....#o##o####....",
        "....#########....",
        "....#########....",
        "....#.#...#.#....",
    ],
    [
        "...###########...",
        "...#o#####o###...",
        "..#############..",
        "...###########...",
        "...#.#.....#.#...",
    ],
    [
        "..#############..",
        "..##o######o###..",
        "#################",
        "..#############..",
        "..#.#.......#.#..",
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_found() {
        for t in Trick::ALL {
            assert_eq!(Trick::named(t.name()), Some(t));
        }
        assert_eq!(Trick::named("chat"), None);
    }

    #[test]
    fn frames_are_well_formed() {
        for rows in TURNS {
            assert!(rows.iter().all(|r| r.len() == 17 && r.bytes().all(|b| b".#o".contains(&b))));
        }
        for keys in Trick::ALL.iter().map(|t| t.keys()).chain([FAREWELL]) {
            for k in keys {
                assert!(k.secs > 0.0);
                if let Body::Turn(n) = k.body {
                    assert!((n as usize) < TURNS.len());
                }
            }
        }
    }

    #[test]
    fn tricks_end_on_the_ground_and_the_farewell_below_it() {
        for t in Trick::ALL {
            assert_eq!(t.keys().last().unwrap().lift, 0.0, "{t:?}");
        }
        // Gövde 10 hücre: bundan aşağısı ekranda görünmez.
        assert!(FAREWELL.last().unwrap().lift <= -10.0);
    }

    #[test]
    fn height_slides_between_frames() {
        let mut p = Player::new(Trick::CoinHop.keys());
        let (mut last, mut top) = (0.0, 0.0_f64);
        while p.step(0.01) {
            let lift = p.key().lift;
            assert!((lift - last).abs() < 1.5, "{last} -> {lift}");
            (last, top) = (lift, top.max(lift));
        }
        assert!(top > 9.0);
    }
}
