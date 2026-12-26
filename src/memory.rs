//! Keeps big blocks of memory for the next one who asks. A step makes and drops hundreds of lists as long as the planet has cells. Windows takes each of
//! them back at once, and then hands out fresh memory page by page, wiped, which took 7% of all the time.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

/// Smaller blocks are left to the system, which reuses them itself.
const BIG: usize = 1 << 15;
/// No more than this is kept, bytes.
const MOST: usize = 256 << 20;
/// Blocks come in four sizes between a power of two and the next.
const SIZES: usize = 80;
const DEEP: usize = 64;

pub struct Keeper;
struct Pile {
    n: usize,
    blocks: [usize; DEEP],
}
static PILES: [Mutex<Pile>; SIZES] = [const { Mutex::new(Pile { n: 0, blocks: [0; DEEP] }) }; SIZES];
static KEPT: AtomicUsize = AtomicUsize::new(0);

/// Which pile a block of `size` bytes belongs to, and how large the blocks in it are.
fn pile(size: usize) -> Option<(usize, usize)> {
    if size < BIG {
        return None;
    }
    let step = 1usize << (usize::BITS - 1 - size.leading_zeros() - 2);
    let whole = size.div_ceil(step) * step;
    let top = usize::BITS - 1 - whole.leading_zeros();
    let k = (top - BIG.trailing_zeros()) as usize * 4 + (whole >> (top - 2)) - 4;
    (k < SIZES).then_some((k, whole))
}
fn big(l: Layout) -> Option<(usize, Layout)> {
    let (k, size) = pile(l.size()).filter(|_| l.align() <= 64)?;
    Some((k, Layout::from_size_align(size, 64).ok()?))
}
fn take(k: usize, size: usize) -> Option<*mut u8> {
    let mut p = PILES[k].lock().ok()?;
    p.n = p.n.checked_sub(1)?;
    KEPT.fetch_sub(size, Relaxed);
    Some(p.blocks[p.n] as *mut u8)
}
// Safety: a block belongs to whoever took it from its pile until it is given back, and comes from the system with the layout it goes back with.
unsafe impl GlobalAlloc for Keeper {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        match big(l) {
            Some((k, whole)) => take(k, whole.size()).unwrap_or_else(|| System.alloc(whole)),
            None => System.alloc(l),
        }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        match big(l) {
            Some((k, whole)) => match take(k, whole.size()) {
                Some(p) => {
                    p.write_bytes(0, l.size());
                    p
                }
                None => System.alloc_zeroed(whole),
            },
            None => System.alloc_zeroed(l),
        }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let Some((k, whole)) = big(l) else { return System.dealloc(p, l) };
        if KEPT.load(Relaxed) + whole.size() <= MOST {
            if let Ok(mut pile) = PILES[k].lock() {
                if pile.n < DEEP {
                    let n = pile.n;
                    (pile.blocks[n], pile.n) = (p as usize, n + 1);
                    KEPT.fetch_add(whole.size(), Relaxed);
                    return;
                }
            }
        }
        System.dealloc(p, whole)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let new = Layout::from_size_align_unchecked(size, l.align());
        match (big(l), big(new)) {
            (None, None) => System.realloc(p, l, size),
            (Some((a, _)), Some((b, _))) if a == b => p,
            _ => {
                let q = self.alloc(new);
                if !q.is_null() {
                    q.copy_from_nonoverlapping(p, l.size().min(size));
                    self.dealloc(p, l);
                }
                q
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_block_fits_its_pile() {
        let mut last = (0, 0);
        for size in (BIG..1 << 22).step_by(997).chain([BIG, 1 << 16, (1 << 16) + 1, (1 << 22) - 1, 1 << 30]) {
            let (k, whole) = pile(size).unwrap();
            assert!(whole >= size && whole <= size + size / 4 + 1, "{size} gets {whole}");
            assert_eq!(pile(whole), Some((k, whole)), "a block of {whole} has to come back to the pile it came from");
            if size > last.0 {
                assert!(k >= last.1);
                last = (size, k);
            }
        }
        assert!(pile(BIG - 1).is_none());
    }
    /// Lists that grow, shrink and come from the pile keep what is in them, and new ones asked for empty are empty.
    #[test]
    fn kept_blocks_are_as_good_as_new() {
        let threads: Vec<_> = (0..4u64)
            .map(|t| {
                std::thread::spawn(move || {
                    for round in 0..200 {
                        let n = 5000 + 700 * ((round * 7 + t as usize) % 13);
                        assert!(vec![0u64; n].iter().all(|&x| x == 0));
                        let mut v: Vec<u64> = vec![];
                        (0..n as u64).for_each(|k| v.push(k ^ t << 32));
                        v.truncate(n / 2);
                        v.shrink_to_fit();
                        assert!(v.iter().enumerate().all(|(k, &x)| x == k as u64 ^ t << 32));
                    }
                })
            })
            .collect();
        threads.into_iter().for_each(|t| t.join().unwrap());
    }
}
