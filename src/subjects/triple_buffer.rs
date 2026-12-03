use crate::{Kind, Subject, Val};

/// Single consumer only.
pub struct TripleBuffer;

impl Subject for TripleBuffer {
    const NAME: &'static str = "triple_buffer";
    const KIND: Kind = Kind::SingleWriter;
    const DESC: &'static str = "Output::read, Input::write. One reader only.";
    const MAX_READERS: usize = 1;
    type Writer = ::triple_buffer::Input<Val>;
    type Reader = ::triple_buffer::Output<Val>;
    crate::per_cell!();

    fn new(init: Val, readers: usize) -> (Self::Writer, Vec<Self::Reader>) {
        assert!(readers <= 1);
        let (i, o) = ::triple_buffer::triple_buffer(&init);
        (i, Some(o).into_iter().take(readers).collect())
    }

    #[inline]
    fn read_with<T>(r: &mut Self::Reader, f: impl FnOnce(&Val) -> T) -> T {
        f(r.read())
    }

    #[inline]
    fn write(w: &mut Self::Writer, v: Val) {
        w.write(v);
    }
}
