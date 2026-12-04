//! Benchmarks comparing Rust RCU-like "single value cell" crates.
//!
//! Every crate is wrapped in a [`Subject`], which reduces it to the three operations all of
//! them share: create a cell with some reader handles, read the current value, and publish a
//! new value. For the benchmark of many cells it also says what a thread keeps to read them all.

pub mod subjects;

/// How long a reader in the `write-held` group stays in each read: `RCU_BENCH_HOLD_US`
/// microseconds, 10 by default. The benchmark and the report both take it from here.
pub fn hold_time() -> std::time::Duration {
    const VAR: &str = "RCU_BENCH_HOLD_US";
    let us: f64 = match std::env::var(VAR) {
        Ok(v) => v
            .parse()
            .unwrap_or_else(|_| panic!("{VAR} must be a number")),
        Err(_) => 10.0,
    };
    assert!(us > 0.0, "{VAR} must be above 0");
    std::time::Duration::from_secs_f64(us / 1e6)
}

/// The value stored in every cell.
///
/// Small and `Copy` so that crates which only support `Copy` types (`seqlock`) can take part.
/// Big enough that copying it is not free.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Val(pub [u64; 4]);

impl Val {
    #[inline]
    pub fn new(v: u64) -> Self {
        Val([v, v.wrapping_add(1), v.wrapping_add(2), v.wrapping_add(3)])
    }

    /// Look at the value: touches the first and last word, and returns the `v` that was given
    /// to [`Val::new`] (or something else if the read was torn).
    #[inline]
    pub fn get(&self) -> u64 {
        let spread = self.0[3].wrapping_sub(self.0[0]).wrapping_sub(3);
        self.0[0].wrapping_add(spread)
    }
}

/// A rough grouping of the subjects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One writer handle, one handle per reader.
    SingleWriter,
    /// A cell any thread may read or replace, usually handing out `Arc`s.
    Shared,
    /// A cell built here on top of a memory reclamation framework.
    Framework,
    /// Locks and other points of reference.
    Reference,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::SingleWriter => "single-writer",
            Kind::Shared => "shared",
            Kind::Framework => "framework",
            Kind::Reference => "reference",
        }
    }
}

/// Name, kind and description of a subject.
pub struct SubjectInfo {
    pub name: &'static str,
    pub kind: Kind,
    pub desc: &'static str,
    pub copy_only: bool,
}

/// One crate (or one way of using a crate), reduced to read and write.
pub trait Subject: 'static {
    /// Name used in benchmark ids and reports. Keep it filesystem friendly.
    const NAME: &'static str;
    /// What sort of thing this is.
    const KIND: Kind;
    /// How the crate is used here, in a sentence.
    const DESC: &'static str;

    /// Whether the crate only stores `Copy` values, handing readers a copy instead of a
    /// reference. Such a cell has no old values to keep alive or to free, which is much of why
    /// it is fast, and cannot hold anything that owns memory.
    const COPY_ONLY: bool = false;

    /// How many readers the subject supports.
    const MAX_READERS: usize = usize::MAX;

    /// Owned by the single writing thread.
    type Writer: Send + 'static;
    /// Owned by one reading thread each.
    type Reader: Send + 'static;

    /// Create a cell holding `init`, and `readers` reader handles for it.
    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>);

    /// Read the current value and hand it to `f`. Access to the value (guard, lock, borrow,
    /// `Arc`, ...) is kept for as long as `f` runs, and given up before this returns.
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T;

    /// Read the current value and look at it.
    #[inline]
    fn read(r: &mut Self::Reader) -> u64 {
        Self::read_with(r, Val::get)
    }

    /// Publish a new value.
    fn write(w: &mut Self::Writer, v: Val);

    /// Many cells that one thread reads: what that thread keeps to read any of them. Most
    /// subjects have a reader handle per cell here ([`PerCell`], through [`per_cell!`]). One
    /// that a program would give something for all of its cells together (a collector, a hazard
    /// pointer) has that once.
    type Cells: Send + 'static;

    /// Create `n` cells for one reading thread. Cell `i` holds `Val::new(i)`. Every cell is an
    /// allocation of its own, the way it would be as a part of whatever it belongs to, and
    /// they are made in the order of their numbers.
    fn new_cells(n: usize) -> Self::Cells;

    /// Read the current value of cell `i` and look at it.
    fn read_cell(cells: &mut Self::Cells, i: usize) -> u64;
}

/// Many cells of a subject that has nothing to share among them: a writer and a reader handle
/// for each.
pub struct PerCell<S: Subject> {
    /// The reader of every cell. Before the writers, to be dropped before them: some subjects
    /// stop handing out values once the writer is gone.
    pub readers: Vec<S::Reader>,
    _writers: Vec<S::Writer>,
}

impl<S: Subject> PerCell<S> {
    pub fn new(n: usize) -> Self {
        let mut readers = Vec::with_capacity(n);
        let mut writers = Vec::with_capacity(n);
        for i in 0..n {
            let (w, mut rs) = S::new(Val::new(i as u64), 1);
            readers.push(rs.pop().expect("one reader"));
            writers.push(w);
        }
        PerCell {
            readers,
            _writers: writers,
        }
    }
}

/// The many cells of a [`Subject`] as a [`PerCell`]: goes into its `impl Subject`.
#[macro_export]
macro_rules! per_cell {
    () => {
        type Cells = $crate::PerCell<Self>;

        fn new_cells(n: usize) -> Self::Cells {
            $crate::PerCell::new(n)
        }

        #[inline]
        fn read_cell(cells: &mut Self::Cells, i: usize) -> u64 {
            Self::read(&mut cells.readers[i])
        }
    };
}

/// Publishes once per `interval` until `stop`, spinning in between. The times to write at are
/// fixed from the start, so a writer that falls behind (it was descheduled, or one write took
/// long) writes without a pause until it has caught up: what is the same for every subject is
/// the number of writes the readers see. A writer that is always behind never pauses.
/// Returns the number of writes.
pub fn paced_writes<S: Subject>(
    w: &mut S::Writer,
    interval: std::time::Duration,
    stop: &std::sync::atomic::AtomicBool,
) -> u64 {
    use std::sync::atomic::Ordering;
    use std::time::Instant;

    let mut writes = 0;
    let mut next = Instant::now();
    loop {
        next += interval;
        while Instant::now() < next && !stop.load(Ordering::Relaxed) {
            std::hint::spin_loop();
        }
        if stop.load(Ordering::Relaxed) {
            return writes;
        }
        writes += 1;
        S::write(w, Val::new(writes));
    }
}

/// All subjects, in the order of [`for_each_subject`].
pub fn subjects() -> Vec<SubjectInfo> {
    let mut all = Vec::new();
    macro_rules! info {
        ($t:ty) => {
            all.push(SubjectInfo {
                name: <$t as Subject>::NAME,
                kind: <$t as Subject>::KIND,
                desc: <$t as Subject>::DESC,
                copy_only: <$t as Subject>::COPY_ONLY,
            });
        };
    }
    for_each_subject!(info);
    all
}

/// Calls `$m!(Type)` once for every subject.
#[macro_export]
macro_rules! for_each_subject {
    ($m:ident) => {
        $m!($crate::subjects::baseline::Leak);
        $m!($crate::subjects::local_rcu::LocalRcu);
        $m!($crate::subjects::local_rcu::LocalRcuCached);
        $m!($crate::subjects::local_rcu::LocalRcuBatched);
        $m!($crate::subjects::local_rcu_left_right::LocalRcuLeftRight);
        $m!($crate::subjects::std_locks::RwLockVal);
        $m!($crate::subjects::std_locks::RwLockArc);
        $m!($crate::subjects::std_locks::MutexArc);
        $m!($crate::subjects::parking_lot::RwLockVal);
        $m!($crate::subjects::parking_lot::RwLockArc);
        $m!($crate::subjects::parking_lot::MutexArc);
        $m!($crate::subjects::tokio_watch::TokioWatch);
        $m!($crate::subjects::triple_buffer::TripleBuffer);
        $m!($crate::subjects::left_right::LeftRight);
        $m!($crate::subjects::swmr_cell::SwmrCell);
        $m!($crate::subjects::swmr_cell::SwmrCellReadPreferred);
        $m!($crate::subjects::read_copy_update::ReadCopyUpdate);
        $m!($crate::subjects::arc_swap::ArcSwap);
        $m!($crate::subjects::arc_swap::ArcSwapLoadFull);
        $m!($crate::subjects::arc_swap::ArcSwapCache);
        $m!($crate::subjects::hazarc::Hazarc);
        $m!($crate::subjects::hazarc::HazarcCache);
        $m!($crate::subjects::aarc::Aarc);
        $m!($crate::subjects::arcshift::ArcShift);
        $m!($crate::subjects::arcu::Arcu);
        $m!($crate::subjects::rcu_cell::RcuCell);
        $m!($crate::subjects::basedrop::Basedrop);
        $m!($crate::subjects::concread::CowCell);
        $m!($crate::subjects::seqlock::SeqLock);
        $m!($crate::subjects::keepcalm::KeepcalmRcu);
        $m!($crate::subjects::crossbeam_epoch::CrossbeamEpoch);
        $m!($crate::subjects::seize::Seize);
        $m!($crate::subjects::sdd::Sdd);
        $m!($crate::subjects::haphazard::Haphazard);
        $m!($crate::subjects::kovan::Kovan);
    };
}
