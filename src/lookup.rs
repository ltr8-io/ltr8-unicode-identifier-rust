//! The reads of a table of three stages: the top table names a group of blocks, the middle table
//! a block of values, and the leaf holds them.

/// The number of the block that holds `cp`, in a table whose blocks have `1 << low` values and
/// whose groups `1 << middle` blocks.
#[inline]
pub(crate) fn block<T: Copy + Into<usize>, U: Copy + Into<usize>>(
    top: &[T],
    middle: &[U],
    low: u32,
    middle_bits: u32,
    cp: u32,
) -> usize {
    let group: usize = top[(cp >> (low + middle_bits)) as usize].into();
    let within = (cp >> low) as usize & ((1 << middle_bits) - 1);
    middle[(group << middle_bits) + within].into()
}

/// Whether the bit of `cp` is set, in a leaf of bits packed eight to a byte.
#[inline]
pub(crate) fn bit(leaves: &[u8], block: usize, low: u32, cp: u32) -> bool {
    let within = (cp & ((1 << low) - 1)) as usize;
    (leaves[(block << (low - 3)) + (within >> 3)] >> (within & 7)) & 1 == 1
}

/// The byte of `cp`, in a leaf of bytes.
#[inline]
pub(crate) fn byte(leaves: &[u8], block: usize, low: u32, cp: u32) -> u8 {
    leaves[(block << low) + (cp & ((1 << low) - 1)) as usize]
}

/// The place of `cp` among keys that are sorted, of which `keys` holds the low byte, and
/// `buckets` the place in the sorted list of the first key of each block of 256 code points.
#[inline]
pub(crate) fn sparse(keys: &[u8], buckets: &[u16], cp: u32) -> Option<usize> {
    let block = (cp >> 8) as usize;
    let (from, to) = (usize::from(buckets[block]), usize::from(buckets[block + 1]));
    let low = (cp & 0xFF) as u8;
    keys[from..to].binary_search(&low).ok().map(|at| from + at)
}
