//! Not a real cell: an `AtomicPtr` whose old values are never freed.
//!
//! This is the floor for the read path (one atomic load) and for the write path (one
//! allocation and one atomic swap).

use crate::{Kind, Subject, Val};
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Arc;

pub struct Leak;

impl Subject for Leak {
    const NAME: &'static str = "baseline-leak";
    const KIND: Kind = Kind::Reference;
    const DESC: &'static str =
        "AtomicPtr whose old values are never freed. The floor: one atomic load per read.";
    type Writer = Arc<AtomicPtr<Val>>;
    type Reader = Arc<AtomicPtr<Val>>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        super::share(AtomicPtr::new(Box::into_raw(Box::new(init))), readers)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        // SAFETY: values are never freed.
        unsafe { f(&*r.load(Ordering::Acquire)) }
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        w.swap(Box::into_raw(Box::new(v)), Ordering::AcqRel);
    }
}
