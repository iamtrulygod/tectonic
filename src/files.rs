//! Where the app puts its files, and what it calls them.
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tectonic::history::when;
use tectonic::params::Params;
use tectonic::saved::ENDING;

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").or(std::env::var_os("HOME")).map(PathBuf::from)
}
/// Pictures and tables go to the user's Pictures folder, or beside the program without one. Their names end with the date and the time.
pub fn picture(name: &str, ending: &str) -> PathBuf {
    let dir = home().map(|h| h.join("Pictures")).filter(|d| d.is_dir()).unwrap_or(".".into()).join("Tectonic");
    let _ = std::fs::create_dir_all(&dir);
    free(&dir, &format!("{name}-{}", stamp(now())), ending)
}
/// Planets are large, so they go where no cloud service copies them.
pub fn planets() -> PathBuf {
    home().map(|h| h.join("Saved Games")).filter(|d| d.is_dir()).unwrap_or(home().unwrap_or(".".into()).join("Pictures")).join("Tectonic")
}
/// A name for a planet at the moment `t`, or for one that is saved again and again.
pub fn planet(dir: &Path, p: &Params, t: Option<f32>) -> PathBuf {
    let what = t.map_or("automatic".into(), when);
    free(dir, &format!("Seed {}, {} km cells, {what}", p.seed, 7680 >> p.level), ENDING)
}
/// Never the name of a file that is there already.
fn free(dir: &Path, name: &str, ending: &str) -> PathBuf {
    let path = |k: u32| dir.join(if k == 1 { format!("{name}.{ending}") } else { format!("{name} ({k}).{ending}") });
    (1..).map(path).find(|p| !p.exists()).unwrap()
}

/// Year, month, day, hour, minute and second by the clock on the wall.
fn stamp(t: [u16; 6]) -> String {
    let [y, mo, d, h, mi, s] = t;
    format!("{y}-{mo:02}-{d:02}-{h:02}{mi:02}{s:02}")
}
#[cfg(windows)]
fn now() -> [u16; 6] {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        weekday: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        ms: u16,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(t: *mut SystemTime);
    }
    let mut t = SystemTime { year: 0, month: 0, weekday: 0, day: 0, hour: 0, minute: 0, second: 0, ms: 0 };
    // It only writes the eight numbers above.
    unsafe { GetLocalTime(&mut t) };
    [t.year, t.month, t.day, t.hour, t.minute, t.second]
}
/// Without help from the system, the time in Greenwich.
#[cfg(not(windows))]
fn now() -> [u16; 6] {
    greenwich(SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_secs()))
}
#[cfg(any(not(windows), test))]
fn greenwich(s: u64) -> [u16; 6] {
    // Count days from 1 March of the year 0, so that leap days end a year.
    let z = s / 86400 + 719468;
    let (era, day) = (z / 146097, z % 146097);
    let year = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let m = (5 * day + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    [year + era * 400 + (month <= 2) as u64, month, day - (153 * m + 2) / 5 + 1, s / 3600 % 24, s / 60 % 60, s % 60].map(|x| x as u16)
}

pub fn ago(t: SystemTime) -> String {
    let m = t.elapsed().map_or(0, |d| d.as_secs() / 60);
    let some = |n: u64, what: &str| format!("{n} {what}{} ago", if n == 1 { "" } else { "s" });
    match m {
        0 => "just now".into(),
        1..60 => some(m, "minute"),
        60..1440 => some(m / 60, "hour"),
        _ => some(m / 1440, "day"),
    }
}
/// Open a folder in the system's file manager.
pub fn show(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let tool = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = std::process::Command::new(tool).arg(dir).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pictures of the present once had the same name, and the second took the place of the first.
    #[test]
    fn files_never_take_the_place_of_others() {
        let dir = std::env::temp_dir().join(format!("tectonic-{}-names", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut seen = vec![];
        for _ in 0..3 {
            let p = free(&dir, "tectonic-Present", "png");
            assert!(!p.exists() && !seen.contains(&p));
            std::fs::write(&p, "x").unwrap();
            seen.push(p);
        }
        let p = Params { seed: 7, level: 7, ..Default::default() };
        assert!(planet(&dir, &p, Some(-2500.0)).ends_with("Seed 7, 60 km cells, 2.50 Ga.planet"));
        assert!(planet(&dir, &p, None).ends_with("Seed 7, 60 km cells, automatic.planet"));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(stamp([2026, 1, 9, 8, 5, 0]), "2026-01-09-080500");
        for (s, t) in [(0, [1970, 1, 1, 0, 0, 0]), (951_782_400, [2000, 2, 29, 0, 0, 0]), (1_798_122_307, [2026, 12, 24, 14, 25, 7])] {
            assert_eq!(greenwich(s), t);
        }
        // The clock on the wall is at most a day from the one in Greenwich.
        let (a, b) = (now(), greenwich(SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs()));
        assert!(a[0].abs_diff(b[0]) <= 1 && a[5].abs_diff(b[5]) % 58 <= 2, "{a:?} {b:?}");
    }
}
