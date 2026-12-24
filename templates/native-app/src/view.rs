//! The screen, from cmf-look's components.

use crate::model::Model;
use cmf_look::{self as look, Batch, Confirm, LvError, Obj, Switch};

pub struct View {
    pub list: Obj,
    pub count: Obj,
    value: Obj,
    pub by_ten: Obj,
    switch: Switch,
    pub reset: Obj,
}

impl View {
    pub fn new(b: &mut Batch, m: &Model, accent: i32) -> Result<View, LvError> {
        look::theme(b)?;
        let (list, _bar) = look::titled_list(b, "Counter", accent)?;
        let (count, _, value) = look::value_row(b, list, "Count", "")?;
        let (by_ten, _, switch) = look::switch_row(b, list, "Count by ten", m.by_ten)?;
        let reset = look::delete_row(b, list, "Reset", "Back to zero", accent)?;
        let v = View { list, count, value, by_ten, switch, reset };
        v.update(b, m)?;
        Ok(v)
    }

    pub fn update(&self, b: &mut Batch, m: &Model) -> Result<(), LvError> {
        b.text(self.value, digits(m.count, &mut [0; 5]))?;
        look::set_switch(b, self.switch, m.by_ten)
    }

    /// Takes the confirm away and gives the crown back to the list.
    pub fn close(&self, b: &mut Batch, c: Confirm) -> Result<(), LvError> {
        b.del(c.root)?;
        b.knob(self.list)
    }
}

/// `n` in decimal.
fn digits(mut n: u16, buf: &mut [u8; 5]) -> &str {
    let mut at = buf.len();
    loop {
        at -= 1;
        buf[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            return core::str::from_utf8(&buf[at..]).unwrap_or("");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wp2_core::lvcmd::{self, Table};

    /// Every batch the app sends, in order, against the loader's own checker (all four of the kit's fonts open).
    #[test]
    fn every_batch_passes_the_loaders_checker() {
        let mut b = Batch::with_buf(Box::leak(Box::new([0; 2048])));
        let mut t = Table::new();
        let mut submit = |b: &mut Batch| {
            assert_eq!(lvcmd::validate(b.bytes(), &t, 0b1111), Ok(()));
            for r in lvcmd::records(b.bytes()) {
                lvcmd::apply(&mut t, &r.unwrap());
            }
            b.clear();
        };
        let mut m = Model::default();
        let v = View::new(&mut b, &m, look::ACCENT).unwrap();
        submit(&mut b);
        m.count = 9999;
        v.update(&mut b, &m).unwrap();
        submit(&mut b);
        let c = look::confirm(&mut b, "Reset the count?", look::ACCENT).unwrap();
        submit(&mut b);
        v.close(&mut b, c).unwrap();
        submit(&mut b);
        assert_eq!(digits(0, &mut [0; 5]), "0");
        assert_eq!(digits(9999, &mut [0; 5]), "9999");
    }
}
