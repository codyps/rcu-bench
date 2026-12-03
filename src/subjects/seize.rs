use crate::{Kind, Subject, Val};
use ::seize::{reclaim, Collector, Guard};
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Arc;

pub struct Cell {
    collector: Collector,
    ptr: AtomicPtr<Val>,
}

impl Drop for Cell {
    fn drop(&mut self) {
        // SAFETY: `&mut self`, nobody else can reach the pointer any more.
        unsafe { drop(Box::from_raw(*self.ptr.get_mut())) }
    }
}

pub struct Seize;

/// Many cells in one collector, which is what a collector is for.
pub struct Cells {
    collector: Collector,
    // boxed on purpose: every cell is an allocation of its own, as for the other subjects
    #[allow(clippy::vec_box)]
    ptrs: Vec<Box<AtomicPtr<Val>>>,
}

impl Drop for Cells {
    fn drop(&mut self) {
        for p in &mut self.ptrs {
            // SAFETY: `&mut self`, nobody else can reach the pointers any more.
            unsafe { drop(Box::from_raw(*p.get_mut())) }
        }
    }
}

impl Subject for Seize {
    const NAME: &'static str = "seize";
    const KIND: Kind = Kind::Framework;
    const DESC: &'static str =
        "AtomicPtr + a Collector; enter + protect per read, retire per write.";
    type Writer = Arc<Cell>;
    type Reader = Arc<Cell>;
    type Cells = Cells;

    fn new_cells(n: usize) -> Self::Cells {
        let ptrs = (0..n)
            .map(|i| Box::new(AtomicPtr::new(Box::into_raw(Box::new(Val::new(i as u64))))))
            .collect();
        Cells {
            collector: Collector::new(),
            ptrs,
        }
    }

    #[inline]
    fn read_cell(cells: &mut Self::Cells, i: usize) -> u64 {
        let guard = cells.collector.enter();
        let p = guard.protect(&cells.ptrs[i], Ordering::Acquire);
        // SAFETY: never null, and the guard keeps the value alive.
        unsafe { &*p }.get()
    }

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        super::share(
            Cell {
                collector: Collector::new(),
                ptr: AtomicPtr::new(Box::into_raw(Box::new(init))),
            },
            readers,
        )
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        let guard = r.collector.enter();
        let p = guard.protect(&r.ptr, Ordering::Acquire);
        // SAFETY: never null, and the guard keeps the value alive.
        f(unsafe { &*p })
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        let old = w.ptr.swap(Box::into_raw(Box::new(v)), Ordering::AcqRel);
        // SAFETY: `old` was just unlinked, came from a `Box`, and is retired once.
        unsafe { w.collector.retire(old, reclaim::boxed) };
    }
}
