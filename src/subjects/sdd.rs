use crate::{Kind, Subject, Val};
use ::sdd::{AtomicOwned, Guard, Owned, Tag};
use std::sync::atomic::Ordering;
use std::sync::Arc;

type Cell = AtomicOwned<Val>;

pub struct Sdd;

impl Subject for Sdd {
    const NAME: &'static str = "sdd";
    const KIND: Kind = Kind::Framework;
    const DESC: &'static str = "AtomicOwned; a Guard per read, a Guard and a swap per write.";
    type Writer = Arc<Cell>;
    type Reader = Arc<Cell>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        super::share(Cell::new(init), readers)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        let guard = Guard::new();
        f(r.load(Ordering::Acquire, &guard).as_ref().unwrap())
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        // sdd has no collector of its own to run: a thread frees what it retired as a side
        // effect of creating and dropping guards. A writer that never made one would keep
        // every old value until its thread ends.
        let _guard = Guard::new();
        // Dropping the returned `Owned` retires the old value.
        drop(w.swap((Some(Owned::new(v)), Tag::None), Ordering::AcqRel));
    }
}
