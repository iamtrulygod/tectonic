//! Planets as files: the pictures of their history, the states from which it can be changed or carried on, and what it was made with.
//!
//! A file is a list of records: what it is about, each picture, each earlier state, the state now, and an end. Each is packed in blocks
//! with a checksum, so damage is noticed. A file is written beside its final place and moved there once it is whole.
use crate::grid::Grid;
use crate::history::{self, Snap};
use crate::params::Params;
use crate::planet::Sim;
use crate::store::{self, In, Store};
use crate::worker::Hit;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use rayon::prelude::*;
use std::cell::Cell;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAGIC: &[u8; 16] = b"TECTONIC PLANET\n";
/// Counts up when the layout below changes. Fields may come and go without that.
const VERSION: u8 = 1;
/// Bytes packed at a time.
const BLOCK: usize = 1 << 22;
/// Ending of the names of finished files, and of files in the making.
pub const ENDING: &str = "planet";
const HALF: &str = "part";

/// What a file is about. It comes first, so a list of planets is quick to make.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub p: Params,
    /// The last moment computed, and where the history is meant to end, Myr.
    pub t: f32,
    pub until: f32,
    pub hits: Vec<Hit>,
    /// The quantities in each picture.
    quantities: Vec<String>,
}
crate::fields!(Info { p, t, until, hits, quantities });
impl Info {
    pub fn new(p: Params, t: f32, until: f32, hits: Vec<Hit>) -> Info {
        Info { p, t, until, hits, quantities: history::quantities() }
    }
}
/// A planet from a file.
pub struct Planet {
    pub info: Info,
    pub snaps: Vec<Arc<Snap>>,
    /// Earlier states, the first of them the beginning.
    pub saves: Vec<Sim>,
    pub now: Sim,
    /// The program has gained or lost quantities since, so history may go on a little differently.
    pub older: bool,
}

const INFO: u8 = 1;
const PICTURE: u8 = 2;
const STATE: u8 = 3;
const NOW: u8 = 4;
const END: u8 = 5;

fn bytes<T: Store>(x: &T, grid: u32) -> Vec<u8> {
    let mut o = grid.to_le_bytes().to_vec();
    store::put(x, &mut o);
    o
}
/// Kind, bytes when unpacked, and each block with its length.
fn write_record(f: &mut impl Write, kind: u8, raw: &[u8]) -> std::io::Result<()> {
    f.write_all(&[kind])?;
    f.write_all(&(raw.len() as u64).to_le_bytes())?;
    let blocks: Vec<std::io::Result<Vec<u8>>> = raw.par_chunks(BLOCK).map(|b| {
        let mut z = ZlibEncoder::new(Vec::with_capacity(b.len() / 2), Compression::fast());
        z.write_all(b)?;
        z.finish()
    }).collect();
    for b in blocks {
        let b = b?;
        f.write_all(&(b.len() as u32).to_le_bytes())?;
        f.write_all(&b)?;
    }
    Ok(())
}
fn read_record(f: &mut impl Read) -> std::io::Result<(u8, Vec<u8>)> {
    let bad = || std::io::Error::other("damaged");
    let (mut kind, mut len) = ([0], [0; 8]);
    f.read_exact(&mut kind)?;
    f.read_exact(&mut len)?;
    let len = u64::from_le_bytes(len) as usize;
    let mut blocks = vec![];
    let mut left = len;
    while left > 0 {
        let mut n = [0; 4];
        f.read_exact(&mut n)?;
        let n = u32::from_le_bytes(n) as usize;
        if n > 2 * BLOCK {
            return Err(bad());
        }
        let mut b = vec![0; n];
        f.read_exact(&mut b)?;
        blocks.push((b, left.min(BLOCK)));
        left -= left.min(BLOCK);
    }
    let raw: Vec<std::io::Result<Vec<u8>>> = blocks.par_iter().map(|(b, n)| {
        let mut o = Vec::with_capacity(*n);
        ZlibDecoder::new(&b[..]).take(*n as u64 + 1).read_to_end(&mut o)?;
        if o.len() == *n { Ok(o) } else { Err(bad()) }
    }).collect();
    let mut all = Vec::with_capacity(len.min(1 << 32));
    for r in raw {
        all.extend(r?);
    }
    Ok((kind[0], all))
}

/// Write a planet to `path` and return the size of the file. `tell` hears how much is done, 0 to 1.
pub fn write(path: &Path, info: &Info, snaps: &[Arc<Snap>], saves: &[Sim], now: &Sim, tell: impl Fn(f32)) -> std::io::Result<u64> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let half = path.with_extension(HALF);
    let go = || -> std::io::Result<u64> {
        let mut f = BufWriter::with_capacity(1 << 20, File::create(&half)?);
        f.write_all(MAGIC)?;
        f.write_all(&[VERSION])?;
        // A state is about ten times as large as a picture.
        let all: usize = snaps.iter().map(|s| s.grid.n).sum::<usize>() + 10 * saves.iter().chain([now]).map(|s| s.g.n).sum::<usize>();
        let done = Cell::new(0);
        let more = |n: usize| {
            done.set(done.get() + n);
            tell(done.get() as f32 / all as f32);
        };
        write_record(&mut f, INFO, &bytes(info, 0))?;
        for s in snaps {
            write_record(&mut f, PICTURE, &bytes(&**s, s.grid.level))?;
            more(s.grid.n);
        }
        for (s, kind) in saves.iter().map(|s| (s, STATE)).chain([(now, NOW)]) {
            write_record(&mut f, kind, &bytes(s, s.g.level))?;
            more(10 * s.g.n);
        }
        write_record(&mut f, END, &[])?;
        f.flush()?;
        // On the disk before it takes the place of an older one.
        f.get_ref().sync_all()?;
        let size = f.get_ref().metadata()?.len();
        drop(f);
        std::fs::rename(&half, path)?;
        Ok(size)
    };
    go().inspect_err(|_| {
        let _ = std::fs::remove_file(&half);
    })
}

fn open(path: &Path) -> Result<(BufReader<File>, Info, bool), String> {
    let mut f = BufReader::with_capacity(1 << 20, File::open(path).map_err(|e| e.to_string())?);
    let mut head = [0; 17];
    f.read_exact(&mut head).map_err(|_| "it is not a planet")?;
    if &head[..16] != MAGIC {
        return Err("it is not a planet".into());
    }
    if head[16] != VERSION {
        return Err("another version of Tectonic wrote it".into());
    }
    let (kind, raw) = read_record(&mut f).map_err(|_| "the file is damaged")?;
    let mut info = Info::default();
    let older = parse(&mut info, &raw).filter(|_| kind == INFO).ok_or("the file is damaged")?.1;
    Ok((f, info, older))
}
/// Read a record into `x`. Returns its grid and whether its fields differ from today's.
fn parse<T: Store>(x: &mut T, raw: &[u8]) -> Option<(u32, bool)> {
    let odd = Cell::new(0);
    let (grid, rest) = raw.split_first_chunk::<4>()?;
    let mut i = In::new(rest, &odd);
    store::fill(x, &mut i)?;
    i.done().then(|| (u32::from_le_bytes(*grid), odd.get() > 0))
}

/// What a file is about, without reading the rest.
pub fn peek(path: &Path) -> Option<Info> {
    open(path).ok().map(|x| x.1)
}
/// A new planet on this grid, to write a stored one over. Each grid is made once, and all states and pictures share it.
fn blank<'a>(have: &'a mut Vec<Sim>, p: &Params, level: u32) -> Option<&'a Sim> {
    if !(4..=8).contains(&level) {
        return None;
    }
    let k = have.iter().position(|s| s.g.level == level).unwrap_or_else(|| {
        have.push(Sim::with_grid(p.clone(), Arc::new(Grid::new(level))));
        have.len() - 1
    });
    Some(&have[k])
}
pub fn read(path: &Path, tell: impl Fn(f32)) -> Result<Planet, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len() as f32;
    let (mut f, info, mut older) = open(path)?;
    older |= info.quantities != history::quantities();
    let mut blanks: Vec<Sim> = vec![];
    let (mut snaps, mut saves, mut now) = (vec![], vec![], None);
    let bad = || "the file is damaged".to_string();
    let mut done = 0u64;
    loop {
        let (kind, raw) = read_record(&mut f).map_err(|_| bad())?;
        let level = raw.first_chunk::<4>().map_or(0, |l| u32::from_le_bytes(*l));
        match kind {
            PICTURE => {
                let mut s = Snap::blank(blank(&mut blanks, &info.p, level).ok_or_else(bad)?.g.clone());
                older |= parse(&mut s, &raw).ok_or_else(bad)?.1;
                snaps.push(Arc::new(s.arranged(&info.quantities).ok_or_else(bad)?));
            }
            STATE | NOW => {
                let mut s = blank(&mut blanks, &info.p, level).ok_or_else(bad)?.clone();
                older |= parse(&mut s, &raw).ok_or_else(bad)?.1;
                let s = s.restored().ok_or_else(bad)?;
                if kind == NOW { now = Some(s) } else { saves.push(s) }
            }
            END => break,
            _ => return Err(bad()),
        }
        done = done.max(std::io::Seek::stream_position(&mut f).unwrap_or(done));
        tell(done as f32 / size);
    }
    match now {
        Some(now) if !saves.is_empty() => Ok(Planet { info, snaps, saves, now, older }),
        _ => Err(bad()),
    }
}

pub fn size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 { format!("{:.1} GB", bytes as f64 / 1e9) } else { format!("{:.0} MB", (bytes as f64 / 1e6).max(1.0)) }
}
/// A saved planet in a folder.
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub info: Info,
    pub size: u64,
    pub when: std::time::SystemTime,
}
/// The planets in a folder, the newest first.
pub fn list(dir: &Path) -> Vec<Entry> {
    let mut l: Vec<Entry> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == ENDING)).filter_map(|path| {
        let (info, m) = (peek(&path)?, std::fs::metadata(&path).ok()?);
        Some(Entry { path, info, size: m.len(), when: m.modified().ok()? })
    }).collect();
    l.sort_by_key(|e| std::cmp::Reverse(e.when));
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{Frame, F};
    use crate::store::Fields;

    /// A file that is gone after the test.
    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Temp {
            Temp(std::env::temp_dir().join(format!("tectonic-{}-{name}.{ENDING}", std::process::id())))
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let _ = std::fs::remove_file(self.0.with_extension(HALF));
        }
    }
    fn info(s: &Sim) -> Info {
        Info::new(s.p.clone(), s.t as f32, 0.0, vec![])
    }
    /// Stored quantities in which two planets differ.
    fn differ(a: &Sim, b: &Sim) -> Vec<&'static str> {
        let get = |s: &Sim, k: usize| {
            let mut o = vec![];
            Sim::put_field(k, std::slice::from_ref(s), |s| s, &mut o);
            o
        };
        (0..Sim::NAMES.len()).filter(|&k| get(a, k) != get(b, k)).map(|k| Sim::NAMES[k]).collect()
    }

    /// Saved at any moment, on the coarse grid, on the fine one and between them, a planet goes on bit for bit as if nothing had happened.
    #[test]
    fn an_opened_planet_goes_on_as_if_it_had_never_been_closed() {
        let file = Temp::new("goes-on");
        for seed in 1..4 {
            let mut s = Sim::new(Params { level: 4, seed, finish: true, t_start: -135.0, crust0: 0.8, impact_flux: 30.0, ..Default::default() });
            let mut grids = [0; 2];
            while s.t < -92.0 {
                for _ in 0..4 {
                    s.step();
                }
                write(&file.0, &info(&s), &[], std::slice::from_ref(&s), &s, |_| ()).unwrap();
                let mut r = read(&file.0, |_| ()).unwrap();
                assert!(!r.older && r.info == info(&s));
                assert_eq!(differ(&s, &r.now), Vec::<&str>::new(), "changed on the way at {}", s.t);
                assert_eq!(differ(&s, &r.saves[0]), Vec::<&str>::new());
                // Long enough for plates to be broken up or joined, which happens every 5 Myr.
                let mut on = s.clone();
                for _ in 0..6 {
                    on.step();
                    r.now.step();
                }
                assert_eq!(differ(&on, &r.now), Vec::<&str>::new(), "went on differently from {}", s.t);
                let (a, b) = (Frame::of(&on), Frame::of(&r.now));
                assert!(a.f == b.f && a.marks == b.marks && a.plate == b.plate);
                grids[s.finer() as usize] += 1;
            }
            assert!(grids[0] > 3 && grids[1] > 3 && !s.craters.is_empty(), "{grids:?}");
        }
    }

    /// The same seed must give the same planet to the last bit, however many threads share the work and whatever else the computer does.
    #[test]
    fn the_number_of_threads_changes_nothing() {
        let run = |threads: usize| {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
            pool.install(|| {
                // On the finer grid for the last part, where the work is split more often. A young, hot planet makes crust in ways that an old one does not.
                let old = Params { level: 5, seed: 2, finish: true, t_start: -112.0, crust0: 0.8, impact_flux: 30.0, ..Default::default() };
                let young = Params { level: 5, seed: 3, impact_flux: 3.0, ..Default::default() };
                [(old, 24), (young, 60)].map(|(p, steps)| {
                    let mut s = Sim::new(p);
                    (0..steps).for_each(|_| s.step());
                    s
                })
            })
        };
        let one = run(1);
        assert!(one[0].finer() && one[1].stats.last().unwrap().volcanism > 0.0);
        for (a, b) in one.iter().zip(run(5)) {
            assert_eq!(differ(a, &b), Vec::<&str>::new(), "five threads made another planet than one");
        }
    }

    #[test]
    fn damaged_files_are_refused_and_a_failed_save_spares_the_last_one() {
        let file = Temp::new("damaged");
        let mut s = Sim::new(Params { level: 4, ..Default::default() });
        s.step();
        let snap = Arc::new(Snap::pack(&Frame::of(&s)));
        write(&file.0, &info(&s), &[snap.clone()], &[s.clone()], &s, |_| ()).unwrap();
        let good = std::fs::read(&file.0).unwrap();
        let r = read(&file.0, |_| ()).unwrap();
        assert_eq!(r.snaps[0].unpack().f, snap.unpack().f);
        assert_eq!(peek(&file.0), Some(info(&s)));
        let mut wrong = vec![good[..good.len() / 2].to_vec(), good[..good.len() - 1].to_vec(), vec![], b"something else entirely".to_vec()];
        for k in 0..40 {
            let mut b = good.clone();
            b[(k * 7919 + 13) * good.len() / (40 * 7919)] ^= 1 << (k % 8);
            wrong.push(b);
        }
        // Packed blocks end with a few bits that mean nothing. Damage there may pass, but only if it changes nothing at all.
        let mut passed = 0;
        for (k, b) in wrong.iter().enumerate() {
            std::fs::write(&file.0, b).unwrap();
            if let Ok(r) = read(&file.0, |_| ()) {
                let same = r.info == info(&s) && differ(&r.now, &s).is_empty() && differ(&r.saves[0], &s).is_empty() && r.snaps.len() == 1 && r.snaps[0].unpack().f == snap.unpack().f;
                assert!(same && k >= 4, "damage {k} went unnoticed");
                passed += 1;
            }
        }
        assert!(passed <= 2, "{passed} of 40 damaged files opened");
        // Something is in the way of the new file.
        std::fs::write(&file.0, &good).unwrap();
        std::fs::create_dir(file.0.with_extension(HALF)).unwrap();
        s.step();
        assert!(write(&file.0, &info(&s), &[], &[s.clone()], &s, |_| ()).is_err());
        std::fs::remove_dir(file.0.with_extension(HALF)).unwrap();
        assert!(std::fs::read(&file.0).unwrap() == good, "the old file is gone");
    }

    /// Pictures of a program with other quantities show those that both know.
    #[test]
    fn pictures_of_an_older_program_are_put_in_order() {
        let mut s = Sim::new(Params { level: 4, ..Default::default() });
        s.step();
        let f = Frame::of(&s);
        // An older program that did not know the temperature and had the height last.
        let mut old = f.f.clone();
        let mut names = history::quantities();
        assert_eq!((names[F::Z as usize].as_str(), names[F::Glacial as usize].as_str(), names.len()), ("Z", "Glacial", history::NFIELD));
        old.remove(F::Temp as usize);
        names.remove(F::Temp as usize);
        let z = old.remove(0);
        names.remove(0);
        old.push(z);
        names.push("Z".into());
        let old = Frame { f: old, t: f.t, grid: f.grid.clone(), plate: f.plate.clone(), marks: f.marks.clone(), plates: f.plates.clone(), craters: vec![], plumes: vec![], o2: 0.0 };
        let new = Snap::pack(&old).arranged(&names).unwrap().unpack();
        let close = |k: F, off: f32| (0..s.g.n).all(|i| (new.get(k, i) - f.get(k, i)).abs() <= off);
        assert!(close(F::Z, 0.05) && close(F::Lake, 0.01) && close(F::Sand, 0.005));
        assert!((0..s.g.n).all(|i| new.get(F::Temp, i) == 0.0));
    }
}
