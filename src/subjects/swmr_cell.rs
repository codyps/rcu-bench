use crate::{Kind, Subject, Val};

pub struct SwmrCell;

impl Subject for SwmrCell {
    const NAME: &'static str = "swmr-cell";
    const KIND: Kind = Kind::SingleWriter;
    const DESC: &'static str = "LocalReader::pin, SwmrCell::store.";
    type Writer = ::swmr_cell::SwmrCell<Val>;
    type Reader = ::swmr_cell::LocalReader<Val>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        let w = ::swmr_cell::SwmrCell::new(init);
        let rs = (0..readers).map(|_| w.local_reader()).collect();
        (w, rs)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        f(&r.pin())
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        w.store(v);
    }
}

/// The `Accelerated` barrier backend (`read_preferred()` before swmr-cell 0.4):
/// moves the barrier cost from the readers to the writer.
pub struct SwmrCellReadPreferred;

impl Subject for SwmrCellReadPreferred {
    const NAME: &'static str = "swmr-cell-read-preferred";
    const KIND: Kind = Kind::SingleWriter;
    const DESC: &'static str =
        "swmr-cell with the Accelerated barrier backend: moves the barrier cost from readers to the writer.";
    type Writer = ::swmr_cell::SwmrCell<Val, ::swmr_cell::Accelerated>;
    type Reader = ::swmr_cell::LocalReader<Val, ::swmr_cell::Accelerated>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        let w = ::swmr_cell::SwmrCell::try_new_accelerated(init)
            .expect("swmr-cell: no accelerated barrier on this OS");
        let rs = (0..readers).map(|_| w.local_reader()).collect();
        (w, rs)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        f(&r.pin())
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        w.try_store(v).expect("swmr-cell: barrier failed");
    }
}
