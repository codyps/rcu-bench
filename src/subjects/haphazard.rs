use crate::{Kind, Subject, Val};
use ::haphazard::{AtomicPtr, HazardPointer};
use std::sync::Arc;

type Cell = AtomicPtr<Val>;

pub struct Haphazard;

/// Each reader keeps one hazard pointer for its whole life.
pub struct Reader {
    cell: Arc<Cell>,
    hp: HazardPointer<'static>,
}

/// Many cells and the one hazard pointer their reader needs: it protects one value at a time.
pub struct Cells {
    hp: HazardPointer<'static>,
    // boxed on purpose: every cell is an allocation of its own, as for the other subjects
    #[allow(clippy::vec_box)]
    cells: Vec<Box<Cell>>,
}

impl Drop for Cells {
    fn drop(&mut self) {
        for c in &self.cells {
            // SAFETY: `&mut self`, nobody else can reach the pointers any more, and the hazard
            // pointer protects nothing between reads.
            unsafe { drop(Box::from_raw(c.load_ptr())) }
        }
    }
}

impl Subject for Haphazard {
    const NAME: &'static str = "haphazard";
    const KIND: Kind = Kind::Framework;
    const DESC: &'static str = "AtomicPtr, one HazardPointer kept per reader; retire per write.";
    type Writer = Arc<Cell>;
    type Reader = Reader;
    type Cells = Cells;

    fn new_cells(n: usize) -> Self::Cells {
        Cells {
            hp: HazardPointer::new(),
            cells: (0..n)
                .map(|i| Box::new(Cell::from(Box::new(Val::new(i as u64)))))
                .collect(),
        }
    }

    #[inline]
    fn read_cell(cells: &mut Self::Cells, i: usize) -> u64 {
        let v = cells.cells[i].safe_load(&mut cells.hp).unwrap().get();
        cells.hp.reset_protection();
        v
    }

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        let (w, rs) = super::share(Cell::from(Box::new(init)), readers);
        let rs = rs
            .into_iter()
            .map(|cell| Reader {
                cell,
                hp: HazardPointer::new(),
            })
            .collect();
        (w, rs)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        let v = f(r.cell.safe_load(&mut r.hp).unwrap());
        r.hp.reset_protection();
        v
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        let old = w.swap(Box::new(v)).unwrap();
        // SAFETY: `old` was just unlinked and can't be loaded again.
        unsafe { old.retire() };
    }
}
