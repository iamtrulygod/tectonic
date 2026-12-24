//! Turns a planet into bytes and back, bit for bit.
//!
//! Lists are stored one field at a time rather than one item at a time, because neighbours in a column of heights resemble each other
//! and pack well. Fields carry their names, so a file still opens after the program has gained or lost a quantity: what is new keeps the
//! value it had before reading, what is gone is skipped.
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Mutex;

/// Bytes still to be read.
pub struct In<'a> {
    b: &'a [u8],
    /// How many fields the file lacks or has too many.
    odd: &'a Cell<u32>,
}
impl<'a> In<'a> {
    pub fn new(b: &'a [u8], odd: &'a Cell<u32>) -> In<'a> {
        In { b, odd }
    }
    pub fn done(&self) -> bool {
        self.b.is_empty()
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.b.split_at_checked(n)?;
        self.b = b;
        Some(a)
    }
    fn count(&mut self) -> Option<usize> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?) as usize)
    }
}

/// Something that can be stored. `f` finds it within each item of a list, so that nothing has to be copied together first.
pub trait Store: Sized + 'static {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>);
    /// Read back over what is there. `None` if the bytes make no sense.
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()>;
}
/// A struct whose fields are stored by name, see `fields!`.
pub trait Fields: Sized + 'static {
    const NAMES: &'static [&'static str];
    fn put_field<S>(k: usize, v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>);
    fn fill_field<S>(k: usize, v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()>;
}

pub fn put<T: Store>(x: &T, o: &mut Vec<u8>) {
    T::put(std::slice::from_ref(x), |x| x, o)
}
pub fn fill<T: Store>(x: &mut T, i: &mut In) -> Option<()> {
    T::fill(std::slice::from_mut(x), |x| x, i)
}

impl<T: Fields> Store for T {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
        o.push(T::NAMES.len() as u8);
        for (k, name) in T::NAMES.iter().enumerate() {
            o.push(name.len() as u8);
            o.extend(name.as_bytes());
            let at = o.len();
            o.extend([0; 8]);
            T::put_field(k, v, f, o);
            let len = (o.len() - at - 8) as u64;
            o[at..at + 8].copy_from_slice(&len.to_le_bytes());
        }
    }
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()> {
        let n = i.take(1)?[0];
        let mut found = 0;
        for _ in 0..n {
            let len = i.take(1)?[0] as usize;
            let name = i.take(len)?;
            let len = i.count()?;
            let mut field = In { b: i.take(len)?, odd: i.odd };
            match T::NAMES.iter().position(|x| x.as_bytes() == name) {
                Some(k) => {
                    T::fill_field(k, v, f, &mut field)?;
                    if !field.done() {
                        return None;
                    }
                    found += 1;
                }
                None => i.odd.set(i.odd.get() + 1),
            }
        }
        i.odd.set(i.odd.get() + T::NAMES.len() as u32 - found);
        Some(())
    }
}

/// Name the fields of a struct that are stored, and those that are not. It does not compile if one is forgotten.
#[macro_export]
macro_rules! fields {
    ($t:ident { $($f:ident),* $(,)? } $(leave { $($(#[$a:meta])* $x:ident),* $(,)? })?) => {
        impl $crate::store::Fields for $t {
            const NAMES: &'static [&'static str] = &[$(stringify!($f)),*];
            fn put_field<S>(k: usize, v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
                let _ = |x: &Self| { let $t { $($f: _,)* $($($(#[$a])* $x: _,)*)? } = x; };
                let mut at = 0..;
                $(if at.next() == Some(k) { return $crate::store::Store::put(v, move |s| &f(s).$f, o); })*
            }
            fn fill_field<S>(k: usize, v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut $crate::store::In) -> Option<()> {
                let mut at = 0..;
                $(if at.next() == Some(k) { return $crate::store::Store::fill(v, move |s| &mut f(s).$f, i); })*
                None
            }
        }
    };
}
/// The same for structs that wrap a single nameless field.
#[macro_export]
macro_rules! wraps {
    ($t:ident) => {
        impl $crate::store::Store for $t {
            fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
                $crate::store::Store::put(v, move |s| &f(s).0, o)
            }
            fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut $crate::store::In) -> Option<()> {
                $crate::store::Store::fill(v, move |s| &mut f(s).0, i)
            }
        }
    };
}

/// Numbers: all their first bytes, then all their second bytes and so on. Signs and exponents repeat a lot, last digits do not.
macro_rules! number {
    ($($t:ty as $w:ty),*) => {$(
        impl Store for $t {
            fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
                for k in 0..size_of::<$w>() {
                    o.extend(v.iter().map(|s| (*f(s) as $w).to_le_bytes()[k]));
                }
            }
            fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()> {
                let n = v.len();
                let b = i.take(n.checked_mul(size_of::<$w>())?)?;
                for (k, s) in v.iter_mut().enumerate() {
                    *f(s) = <$w>::from_le_bytes(std::array::from_fn(|q| b[q * n + k])) as $t;
                }
                Some(())
            }
        }
    )*};
}
number!(u8 as u8, u16 as u16, u32 as u32, u64 as u64, usize as u64, f32 as f32, f64 as f64);

impl Store for bool {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
        o.extend(v.iter().map(|s| *f(s) as u8));
    }
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()> {
        let b = i.take(v.len())?;
        v.iter_mut().zip(b).for_each(|(s, &b)| *f(s) = b != 0);
        Some(())
    }
}
impl<T: Store, const N: usize> Store for [T; N] {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
        (0..N).for_each(|k| T::put(v, move |s| &f(s)[k], o));
    }
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()> {
        (0..N).try_for_each(|k| T::fill(v, move |s| &mut f(s)[k], i))
    }
}
impl<A: Store, B: Store> Store for (A, B) {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
        A::put(v, move |s| &f(s).0, o);
        B::put(v, move |s| &f(s).1, o);
    }
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()> {
        A::fill(v, move |s| &mut f(s).0, i)?;
        B::fill(v, move |s| &mut f(s).1, i)
    }
}
impl<T: Store + Default> Store for Vec<T> {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
        for l in v.iter().map(f) {
            o.extend((l.len() as u64).to_le_bytes());
            T::put(l, |x| x, o);
        }
    }
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()> {
        for l in v.iter_mut().map(f) {
            let n = i.count()?;
            // Everything takes at least a byte, so a longer list can only be nonsense.
            if n > i.b.len() {
                return None;
            }
            *l = std::iter::repeat_with(T::default).take(n).collect();
            T::fill(l, |x| x, i)?;
        }
        Some(())
    }
}
impl<T: Store + Default> Store for Option<T> {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
        o.extend(v.iter().map(|s| f(s).is_some() as u8));
        let some: Vec<&T> = v.iter().filter_map(|s| f(s).as_ref()).collect();
        T::put(&some, |x| x, o);
    }
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()> {
        let b = i.take(v.len())?;
        let mut some: Vec<T> = b.iter().filter(|&&b| b != 0).map(|_| T::default()).collect();
        T::fill(&mut some, |x| x, i)?;
        let mut some = some.into_iter();
        v.iter_mut().zip(b).for_each(|(s, &b)| *f(s) = if b != 0 { some.next() } else { None });
        Some(())
    }
}
impl Store for String {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
        for s in v.iter().map(f) {
            o.extend((s.len() as u64).to_le_bytes());
            o.extend(s.as_bytes());
        }
    }
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()> {
        for s in v.iter_mut().map(f) {
            let n = i.count()?;
            *s = String::from_utf8(i.take(n)?.to_vec()).ok()?;
        }
        Some(())
    }
}
/// Names of craters. Each is kept once for as long as the program runs.
impl Store for &'static str {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
        let own: Vec<String> = v.iter().map(|s| f(s).to_string()).collect();
        String::put(&own, |x| x, o);
    }
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()> {
        static KNOWN: Mutex<Vec<&'static str>> = Mutex::new(vec![]);
        let mut own = vec![String::new(); v.len()];
        String::fill(&mut own, |x| x, i)?;
        let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        for (s, name) in v.iter_mut().zip(own) {
            *f(s) = match known.iter().find(|k| **k == name) {
                Some(k) => k,
                None => {
                    known.push(name.leak());
                    known.last().unwrap()
                }
            };
        }
        Some(())
    }
}
impl<K: Store + Default + Ord + Copy + std::hash::Hash, V: Store + Default + Copy> Store for HashMap<K, V> {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
        let own: Vec<Vec<(K, V)>> = v.iter().map(|s| {
            let mut l: Vec<(K, V)> = f(s).iter().map(|(k, v)| (*k, *v)).collect();
            l.sort_by_key(|x| x.0);
            l
        }).collect();
        Store::put(&own, |x| x, o);
    }
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut In) -> Option<()> {
        let mut own: Vec<Vec<(K, V)>> = v.iter().map(|_| vec![]).collect();
        Store::fill(&mut own, |x| x, i)?;
        v.iter_mut().zip(own).for_each(|(s, l)| *f(s) = l.into_iter().collect());
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, Default, PartialEq)]
    struct Then {
        height: f32,
        gone: [u16; 3],
        names: Vec<String>,
        at: Option<(u64, bool)>,
        pairs: HashMap<(u32, u32), bool>,
    }
    fields!(Then { height, gone, names, at, pairs });
    /// The same thing in a later program.
    #[derive(Clone, Debug, PartialEq)]
    struct Now {
        at: Option<(u64, bool)>,
        new: f64,
        height: f32,
        names: Vec<String>,
        pairs: HashMap<(u32, u32), bool>,
        scratch: u8,
    }
    fields!(Now { at, new, height, names, pairs } leave { scratch });
    impl Default for Now {
        fn default() -> Now {
            Now { at: None, new: 7.5, height: 0.0, names: vec![], pairs: HashMap::new(), scratch: 3 }
        }
    }

    fn read<T: Store>(x: &mut T, b: &[u8]) -> Option<u32> {
        let odd = Cell::new(0);
        let mut i = In::new(b, &odd);
        fill(x, &mut i)?;
        i.done().then(|| odd.get())
    }

    #[test]
    fn everything_comes_back_bit_for_bit() {
        let v: Vec<Then> = (0..50).map(|k| Then {
            height: [f32::NAN, -0.0, f32::MIN_POSITIVE / 8.0, k as f32 / 3.0][k % 4],
            gone: [k as u16, 65535, 0],
            names: (0..k % 3).map(|q| format!("crater {q} \u{e9}")).collect(),
            at: (k % 2 == 0).then_some((u64::MAX - k as u64, k % 4 == 0)),
            pairs: (0..k as u32).map(|q| ((q, 90 - q), q % 3 == 0)).collect(),
        }).collect();
        let mut b = vec![];
        put(&v, &mut b);
        let mut back: Vec<Then> = vec![];
        assert_eq!(read(&mut back, &b), Some(0));
        let mut again = vec![];
        put(&back, &mut again);
        assert!(b == again && back.len() == 50 && back[0].height.is_nan() && back[1].height.is_sign_negative());
        assert_eq!((&back[7], &back[30]), (&v[7], &v[30]));
    }

    #[test]
    fn files_of_an_older_program_still_open() {
        let old = Then { height: 2.5, gone: [1, 2, 3], names: vec!["a".into()], at: Some((9, true)), pairs: [((1, 2), true)].into() };
        let mut b = vec![];
        put(&vec![old.clone(); 3], &mut b);
        let mut now: Vec<Now> = vec![];
        // Each of them lacks `new` and has `gone`, which counts once for the list.
        assert_eq!(read(&mut now, &b), Some(2));
        assert_eq!(now, vec![Now { at: old.at, height: 2.5, names: old.names, pairs: old.pairs, ..Default::default() }; 3]);
    }

    #[test]
    fn nonsense_is_refused() {
        let mut b = vec![];
        put(&vec![Then { names: vec!["abc".into(); 4], ..Default::default() }; 5], &mut b);
        for n in 0..b.len() {
            assert_eq!(read(&mut Vec::<Then>::new(), &b[..n]), None, "{n} of {} bytes were enough", b.len());
        }
        b.push(0);
        assert_eq!(read(&mut Vec::<Then>::new(), &b), None);
        assert_eq!(read(&mut Vec::<u8>::new(), &[255; 40]), None);
    }
}
