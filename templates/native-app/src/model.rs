//! What the app knows, without the screen: tested on the computer.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Model {
    pub count: u16,
    pub by_ten: bool,
}

impl Model {
    pub fn add(&mut self) {
        self.count = self.count.saturating_add(if self.by_ten { 10 } else { 1 }).min(9999);
    }

    pub fn save(&self) -> [u8; 3] {
        let [a, b] = self.count.to_le_bytes();
        [a, b, self.by_ten as u8]
    }

    /// The saved bytes, or a fresh start when they are not this app's.
    pub fn load(bytes: &[u8]) -> Model {
        match *bytes {
            [a, b, ten] => Model { count: u16::from_le_bytes([a, b]).min(9999), by_ten: ten == 1 },
            _ => Model::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_keeps_it() {
        let mut m = Model::default();
        m.add();
        m.by_ten = true;
        m.add();
        assert_eq!(m.count, 11);
        assert_eq!(Model::load(&m.save()), m);
        assert_eq!(Model::load(&[]), Model::default());
    }
}
