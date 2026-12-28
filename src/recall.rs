//! Terminaldeki gibi: `↑` ve `↓` daha önce sorulanları yazı kutusuna getirir.

#[derive(Default)]
pub struct Recall {
    asked: Vec<String>,
    /// Gösterilen sorunun sırası. `None` ise kullanıcının kendi yazdığı duruyor.
    at: Option<usize>,
    /// Geçmişe bakmadan önce yazılmış olan.
    draft: String,
}

impl Recall {
    pub fn push(&mut self, question: &str) {
        if self.asked.last().is_none_or(|q| q != question) {
            self.asked.push(question.to_owned());
        }
        self.at = None;
        self.draft.clear();
    }

    /// Bir önceki soru. `current` kutuda o an yazandır, dönünce geri gelsin diye saklanır.
    pub fn older(&mut self, current: &str) -> Option<&str> {
        let next = self.at.unwrap_or(self.asked.len()).checked_sub(1)?;
        if self.at.is_none() {
            self.draft = current.to_owned();
        }
        self.at = Some(next);
        Some(&self.asked[next])
    }

    /// Bir sonraki soru, en sonda kullanıcının yazdığı.
    pub fn newer(&mut self) -> Option<&str> {
        let next = self.at? + 1;
        self.at = (next < self.asked.len()).then_some(next);
        Some(self.at.map_or(&self.draft, |i| &self.asked[i]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_back_and_returns_to_the_draft() {
        let mut r = Recall::default();
        assert_eq!(r.older("x"), None);
        assert_eq!(r.newer(), None);
        for q in ["bir", "iki", "iki", "üç"] {
            r.push(q);
        }
        assert_eq!(r.newer(), None, "zaten en sonda");
        assert_eq!(r.older("yarım"), Some("üç"));
        assert_eq!(r.older("üç"), Some("iki"));
        assert_eq!(r.older("iki"), Some("bir"), "art arda aynı soru bir kez");
        assert_eq!(r.older("bir"), None);
        assert_eq!(r.newer(), Some("iki"));
        assert_eq!(r.newer(), Some("üç"));
        assert_eq!(r.newer(), Some("yarım"));
        assert_eq!(r.newer(), None);
        // Yeni soru sorulunca yine en sondan başlar.
        r.older("");
        r.push("dört");
        assert_eq!(r.older(""), Some("dört"));
    }
}
