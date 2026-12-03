use crate::{Kind, Subject, Val};
use tokio::sync::watch;

pub struct TokioWatch;

impl Subject for TokioWatch {
    const NAME: &'static str = "tokio-watch";
    const KIND: Kind = Kind::Reference;
    const DESC: &'static str = "Receiver::borrow, Sender::send_replace.";
    type Writer = watch::Sender<Val>;
    type Reader = watch::Receiver<Val>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        let (tx, rx) = watch::channel(init);
        let rs = (0..readers).map(|_| rx.clone()).collect();
        (tx, rs)
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        f(&r.borrow())
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        w.send_replace(v);
    }
}
