use crate::{Kind, Subject, Val};
use ::basedrop::{Collector, Handle, Shared, SharedCell};
use std::sync::Arc;

pub struct Basedrop;

/// The writer also plays the collector thread: it collects after every write.
pub struct Writer {
    cell: Arc<SharedCell<Val>>,
    collector: Collector,
    handle: Handle,
}

/// Many cells with one collector for all of them, which is how a collector is meant to be used.
pub struct Cells {
    cells: Vec<Arc<SharedCell<Val>>>,
    collector: Collector,
    _handle: Handle,
}

impl Drop for Cells {
    fn drop(&mut self) {
        // the values go to the collector, which frees nothing unless it is told to
        self.cells.clear();
        self.collector.collect();
    }
}

impl Subject for Basedrop {
    const NAME: &'static str = "basedrop";
    const KIND: Kind = Kind::Shared;
    const DESC: &'static str =
        "SharedCell::get, set; the writer runs the Collector after every write.";
    type Writer = Writer;
    type Reader = Arc<SharedCell<Val>>;
    type Cells = Cells;

    fn new_cells(n: usize) -> Self::Cells {
        let collector = Collector::new();
        let handle = collector.handle();
        let cells = (0..n)
            .map(|i| Arc::new(SharedCell::new(Shared::new(&handle, Val::new(i as u64)))))
            .collect();
        Cells {
            cells,
            collector,
            _handle: handle,
        }
    }

    #[inline]
    fn read_cell(cells: &mut Self::Cells, i: usize) -> u64 {
        cells.cells[i].get().get()
    }

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        let collector = Collector::new();
        let handle = collector.handle();
        let (cell, rs) = super::share(SharedCell::new(Shared::new(&handle, init)), readers);
        (
            Writer {
                cell,
                collector,
                handle,
            },
            rs,
        )
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        f(&r.get())
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        w.cell.set(Shared::new(&w.handle, v));
        w.collector.collect();
    }
}
