use crate::{Kind, Subject, Val};
use std::sync::Arc;

type Cell = ::arc_swap::ArcSwap<Val>;

/// `load()`: a `Guard`, usually without touching the reference count.
pub struct ArcSwap;

impl Subject for ArcSwap {
    const NAME: &'static str = "arc-swap";
    const KIND: Kind = Kind::Shared;
    const DESC: &'static str =
        "ArcSwap::load (a Guard, usually without touching the reference count).";
    type Writer = Arc<Cell>;
    type Reader = Arc<Cell>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        super::share(Cell::from_pointee(init), readers)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        f(&r.load())
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        w.store(Arc::new(v));
    }
}

/// `load_full()`: an owned `Arc`.
pub struct ArcSwapLoadFull;

impl Subject for ArcSwapLoadFull {
    const NAME: &'static str = "arc-swap-load_full";
    const KIND: Kind = Kind::Shared;
    const DESC: &'static str = "ArcSwap::load_full (an owned Arc).";
    type Writer = Arc<Cell>;
    type Reader = Arc<Cell>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        super::share(Cell::from_pointee(init), readers)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        f(&r.load_full())
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        w.store(Arc::new(v));
    }
}

/// A per-reader `Cache`.
pub struct ArcSwapCache;

impl Subject for ArcSwapCache {
    const NAME: &'static str = "arc-swap-cache";
    const KIND: Kind = Kind::Shared;
    const DESC: &'static str = "A Cache per reader.";
    type Writer = Arc<Cell>;
    type Reader = ::arc_swap::cache::Cache<Arc<Cell>, Arc<Val>>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        let (w, rs) = super::share(Cell::from_pointee(init), readers);
        (
            w,
            rs.into_iter().map(::arc_swap::cache::Cache::new).collect(),
        )
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        f(r.load())
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        w.store(Arc::new(v));
    }
}
