//! Coupled geodynamic / surface / climate simulation of an Earth-like planet.
//! See docs/MODEL.md for the equations and their sources.
pub mod atlas;
pub mod biome;
pub mod grid;
pub mod history;
pub mod layers;
pub mod math;
mod memory;
pub mod params;
pub mod planet;
pub mod saved;
pub mod store;
pub mod playback;
pub mod symbols;
pub mod worker;
pub mod render;
pub mod sky;

#[global_allocator]
static MEMORY: memory::Keeper = memory::Keeper;

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    /// The list of bugs says which test guards against each. One had been renamed, and its bug seemed unguarded.
    #[test]
    fn every_test_named_in_the_documents_exists() {
        fn read(dir: &Path, end: &str, all: &mut String) {
            for file in fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
                if file.is_dir() {
                    read(&file, end, all);
                } else if file.to_string_lossy().ends_with(end) {
                    all.push_str(&fs::read_to_string(&file).unwrap());
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut code, mut docs) = (String::new(), String::new());
        read(&root.join("src"), ".rs", &mut code);
        read(&root.join("docs"), ".md", &mut docs);
        // Names of tests are the only words between backticks with three underscores or more.
        let named: Vec<&str> = docs.split('`').filter(|w| w.matches('_').count() > 2 && w.chars().all(|c| c == '_' || c.is_ascii_lowercase() || c.is_ascii_digit())).collect();
        let lost: Vec<&str> = named.iter().copied().filter(|w| !code.contains(&format!("fn {w}"))).collect();
        assert!(named.len() > 100, "only {} tests are named", named.len());
        assert!(lost.is_empty(), "these tests are named in docs but do not exist: {lost:?}");
    }
}
