use crate::{Kind, Subject, Val};
use ::local_rcu_left_right::{Absorb, ReadHandle, WriteHandle};

/// The whole value is the "data structure", and the only operation is "replace it", as for
/// `left-right`.
#[derive(Clone)]
pub struct Slot(Val);

impl Absorb<Val> for Slot {
    fn absorb_first(&mut self, operation: &mut Val, _other: &Self) {
        self.0 = *operation;
    }

    fn sync_with(&mut self, first: &Self) {
        self.0 = first.0;
    }
}

/// `left-right` built on `local-rcu`: two copies of the value, and a writer that waits for the
/// readers to leave the old copy before it writes to it.
pub struct LocalRcuLeftRight;

impl Subject for LocalRcuLeftRight {
    const NAME: &'static str = "local-rcu-left-right";
    const KIND: Kind = Kind::SingleWriter;
    const DESC: &'static str = "left-right built on local-rcu (two copies of the value, the writer waits for the readers to leave the old one). Used as left-right is: the only operation replaces the value; append + publish per write.";
    type Writer = WriteHandle<Slot, Val>;
    type Reader = ReadHandle<Slot>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        let (w, r) = ::local_rcu_left_right::new_from_empty::<Slot, Val>(Slot(init));
        let rs = (0..readers).map(|_| r.clone()).collect();
        (w, rs)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        f(&r.enter().unwrap().0)
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        w.append(v);
        w.publish();
    }
}
