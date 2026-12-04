//! The locks of `parking_lot`, used the way the std ones are in [`super::std_locks`].

use crate::{Kind, Subject, Val};
use parking_lot::{Mutex, RwLock};
use std::sync::Arc;

/// `Arc<parking_lot::RwLock<T>>`: read in place under the lock.
pub struct RwLockVal;

impl Subject for RwLockVal {
    const NAME: &'static str = "parking-lot-rwlock";
    const KIND: Kind = Kind::Reference;
    const DESC: &'static str = "Arc<parking_lot::RwLock<T>>, read in place under the lock.";
    type Writer = Arc<RwLock<Val>>;
    type Reader = Arc<RwLock<Val>>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        super::share(RwLock::new(init), readers)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        f(&r.read())
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        *w.write() = v;
    }
}

/// `parking_lot::RwLock<Arc<T>>`: clone the `Arc` under the lock, read outside of it.
pub struct RwLockArc;

impl Subject for RwLockArc {
    const NAME: &'static str = "parking-lot-rwlock-arc";
    const KIND: Kind = Kind::Reference;
    const DESC: &'static str = "parking_lot::RwLock<Arc<T>>, clone the Arc under the lock.";
    type Writer = Arc<RwLock<Arc<Val>>>;
    type Reader = Arc<RwLock<Arc<Val>>>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        super::share(RwLock::new(Arc::new(init)), readers)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        let v = r.read().clone();
        f(&v)
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        let old = std::mem::replace(&mut *w.write(), Arc::new(v));
        drop(old);
    }
}

/// `parking_lot::Mutex<Arc<T>>`: clone the `Arc` under the lock, read outside of it.
pub struct MutexArc;

impl Subject for MutexArc {
    const NAME: &'static str = "parking-lot-mutex-arc";
    const KIND: Kind = Kind::Reference;
    const DESC: &'static str = "parking_lot::Mutex<Arc<T>>, clone the Arc under the lock.";
    type Writer = Arc<Mutex<Arc<Val>>>;
    type Reader = Arc<Mutex<Arc<Val>>>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        super::share(Mutex::new(Arc::new(init)), readers)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        let v = r.lock().clone();
        f(&v)
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        let old = std::mem::replace(&mut *w.lock(), Arc::new(v));
        drop(old);
    }
}
