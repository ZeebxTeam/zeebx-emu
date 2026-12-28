//! The Z-Wheel's own files, handed to whoever draws the interface by path.
//!
//! The HTPC themes want what the Z-Wheel shows — the opening (`opening_low.gif`), the stage
//! backdrop (`stage_background.bmp`), the large box art, the rating, the music. **Zeebx does not
//! ship any of it**: the files come from the Z-Wheel the user pointed the emulator at, or the one
//! found in the ROM folder, and a theme without a Z-Wheel gets nothing and draws its own.
//!
//! Paths are relative to the module folder (`mod/<id>/`, where `tectoy.mod` and `tt_game_info`
//! are), because that is where the package keeps them: the opening and the stage are at its root,
//! the per-game folders under `assets/`. The guest's own paths start with `./` (`./assets/games/…`
//! in `GAMEINFO`), and that prefix is accepted.
//!
//! QML loads images, GIFs and sounds from a file, not from bytes. A loose package is served in
//! place; a zipped one has each file extracted the first time it is asked for, into the cache,
//! under a folder named after the zip's path, size and date — a different Z-Wheel, or the same
//! one replaced, never reads another's files.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::zwheel_metadata::Source;

/// Under [`crate::loader::archive::cache_dir`].
const CACHE: &str = "z-wheel-assets";

/// The files of one Z-Wheel package.
pub struct ZWheelAssets {
    kind: Kind,
}

enum Kind {
    /// The module folder on disk.
    Dir(PathBuf),
    Zip {
        archive: zip::ZipArchive<std::fs::File>,
        /// Each file under the module folder, by its lowercase relative path, with its name in
        /// the archive.
        names: HashMap<String, String>,
        /// Where its files are extracted to.
        cache: PathBuf,
    },
}

impl ZWheelAssets {
    /// The package at `path` — the `.zip`, the folder or the `.mod`, as
    /// [`crate::ui::zwheel_metadata::ZWheelMetadata::load`] takes it.
    pub fn open(path: &Path) -> Option<Self> {
        let cache_root = crate::loader::archive::cache_dir().join(CACHE);
        Self::open_with_cache(path, &cache_root)
    }

    fn open_with_cache(path: &Path, cache_root: &Path) -> Option<Self> {
        let kind = match Source::open(path)? {
            Source::Dir(dir) => Kind::Dir(dir),
            Source::Zip(archive, prefix) => {
                let names = archive
                    .file_names()
                    .filter_map(|name| {
                        let name = name.ok()?;
                        let relative = name.strip_prefix(prefix.as_str())?;
                        (!relative.is_empty() && !name.ends_with('/'))
                            .then(|| (relative.to_ascii_lowercase(), name.to_string()))
                    })
                    .collect();
                let stamp = stamp(path);
                // Only the current package's extractions are kept: the folder of a Z-Wheel that
                // was replaced or swapped would otherwise stay in the cache forever.
                if let Ok(entries) = std::fs::read_dir(cache_root) {
                    for entry in entries.flatten() {
                        if entry.file_name() != stamp.as_str() {
                            let _ = std::fs::remove_dir_all(entry.path());
                        }
                    }
                }
                Kind::Zip {
                    archive,
                    names,
                    cache: cache_root.join(stamp),
                }
            }
        };
        Some(Self { kind })
    }

    /// The file on disk for `relative`, extracting it when the package is a zip. `None` when the
    /// package does not have it or the path tries to leave the module folder.
    ///
    /// The console's file system ignores case, and the package itself is not consistent
    /// (`Wheel_t.qxt` is referenced as `wheel_t.qxt`): the lookup ignores it too.
    pub fn path(&mut self, relative: &str) -> Option<PathBuf> {
        let relative = clean(relative)?;
        match &mut self.kind {
            Kind::Dir(dir) => find_ignoring_case(dir, &relative),
            Kind::Zip {
                archive,
                names,
                cache,
            } => {
                let name = names.get(&relative.to_ascii_lowercase())?;
                let target = cache.join(&relative);
                if target.is_file() {
                    return Some(target);
                }
                let mut entry = archive.by_name(name).ok()?;
                let mut data = Vec::with_capacity(entry.size() as usize);
                entry.read_to_end(&mut data).ok()?;
                std::fs::create_dir_all(target.parent()?).ok()?;
                // Written beside and renamed: a half-written file is never served as whole.
                let partial = target.with_extension("partial");
                std::fs::write(&partial, &data).ok()?;
                std::fs::rename(&partial, &target).ok()?;
                Some(target)
            }
        }
    }
}

/// `relative` as forward-slash components, without `./`, or `None` when it is absolute or climbs
/// out of the package.
fn clean(relative: &str) -> Option<String> {
    let relative = relative.replace('\\', "/");
    let relative = relative.trim_start_matches("./");
    if relative.starts_with('/') {
        return None;
    }
    let parts: Vec<&str> = relative.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    let invalid = |part: &&str| *part == ".." || part.contains(':');
    if parts.is_empty() || parts.iter().any(invalid) {
        return None;
    }
    Some(parts.join("/"))
}

/// `relative` under `dir`, matching each component without regard to case when the exact one is
/// not there.
fn find_ignoring_case(dir: &Path, relative: &str) -> Option<PathBuf> {
    let exact = dir.join(relative);
    if exact.is_file() {
        return Some(exact);
    }
    let mut current = dir.to_path_buf();
    for part in relative.split('/') {
        let exact = current.join(part);
        current = if exact.exists() {
            exact
        } else {
            std::fs::read_dir(&current)
                .ok()?
                .flatten()
                .find(|entry| entry.file_name().to_string_lossy().eq_ignore_ascii_case(part))?
                .path()
        };
    }
    current.is_file().then_some(current)
}

/// The cache folder's name for the zip at `path`: changes when the zip is another or is replaced.
fn stamp(path: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()).hash(&mut hasher);
    if let Ok(metadata) = std::fs::metadata(path) {
        metadata.len().hash(&mut hasher);
        metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|time| time.as_secs())
            .hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zeebx-zwheel-assets-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_path_never_leaves_the_package() {
        assert_eq!(clean("./assets/games/1/boxartlg.jpg").as_deref(), Some("assets/games/1/boxartlg.jpg"));
        assert_eq!(clean("assets\\games\\1\\rating.jpg").as_deref(), Some("assets/games/1/rating.jpg"));
        assert_eq!(clean("opening_low.gif").as_deref(), Some("opening_low.gif"));
        for bad in ["", "/etc/passwd", "../tectoy.mod", "assets/../../x", "C:/x", "c:x", "./"] {
            assert_eq!(clean(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_loose_package_is_served_in_place_ignoring_case() {
        let root = scratch("dir");
        let module = root.join("mod").join("274755");
        std::fs::create_dir_all(module.join("assets/stage_slides/50081")).unwrap();
        std::fs::write(module.join("tt_game_info"), b"").unwrap();
        std::fs::write(module.join("opening_low.gif"), b"GIF89a").unwrap();
        std::fs::write(module.join("assets/stage_slides/50081/Wheel_t.qxt"), b"QX").unwrap();

        let mut assets = ZWheelAssets::open_with_cache(&root, &root.join("cache")).unwrap();
        assert_eq!(assets.path("opening_low.gif"), Some(module.join("opening_low.gif")));
        let texture = assets.path("./assets/stage_slides/50081/wheel_t.qxt").unwrap();
        assert_eq!(std::fs::read(texture).unwrap(), b"QX");
        assert_eq!(assets.path("missing.png"), None);
        assert_eq!(assets.path("../274755/opening_low.gif"), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_zipped_package_is_extracted_on_demand() {
        let root = scratch("zip");
        let zip_path = root.join("Z-Wheel.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for (name, data) in [
            ("Z-Wheel/mod/274755/tt_game_info", &b""[..]),
            ("Z-Wheel/mod/274755/opening_low.gif", b"GIF89a"),
            ("Z-Wheel/mod/274755/assets/games/7/boxartlg.jpg", b"JPEG"),
            ("Z-Wheel/mif/274755.mif", b"MIF"),
        ] {
            writer.start_file(name, options).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();

        let cache = root.join("cache");
        // What a previous Z-Wheel left in the cache goes away.
        std::fs::create_dir_all(cache.join("0000000000000000")).unwrap();
        let mut assets = ZWheelAssets::open_with_cache(&zip_path, &cache).unwrap();
        assert!(!cache.join("0000000000000000").exists());

        let gif = assets.path("opening_low.gif").unwrap();
        assert!(gif.starts_with(&cache));
        assert_eq!(std::fs::read(&gif).unwrap(), b"GIF89a");
        let cover = assets.path("Assets/Games/7/BoxArtLg.jpg").unwrap();
        assert_eq!(std::fs::read(cover).unwrap(), b"JPEG");
        // Outside the module folder, even though it is in the zip.
        assert_eq!(assets.path("../../mif/274755.mif"), None);
        assert_eq!(assets.path("mif/274755.mif"), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// With the real package: `ZEEBX_Z_WHEEL=<zip or dir> cargo test --release zwheel_assets --
/// --ignored`.
#[cfg(test)]
mod real_package {
    use super::*;
    use crate::ui::zwheel_metadata::ZWheelMetadata;

    #[test]
    #[ignore]
    fn the_real_packages_files_resolve_for_every_game() {
        let path = PathBuf::from(std::env::var("ZEEBX_Z_WHEEL").expect("ZEEBX_Z_WHEEL"));
        let metadata = ZWheelMetadata::load(&path).expect("metadata");
        let mut assets = ZWheelAssets::open(&path).expect("assets");
        for name in ["opening_low.gif", "stage_background.bmp", "transitions.png", "stage_top_anim.qxa"] {
            assert!(assets.path(name).is_some(), "{name}");
        }
        let (mut games, mut scenes) = (0, 0);
        for entry in metadata.entries() {
            games += 1;
            assert!(assets.path(&format!("{}/boxart.bmp", entry.folder)).is_some(), "{}", entry.folder);
            if let Some(scene) = &entry.scene {
                scenes += 1;
                assert!(assets.path(&format!("{scene}/slidemodel.qxm")).is_some(), "{scene}");
                assert!(assets.path(&format!("{scene}/slideanim.qxa")).is_some(), "{scene}");
            }
        }
        println!("{games} games, {scenes} with a scene");
        // 12 in TecToy's package; more when slides were added to it.
        assert!(scenes >= 12, "{scenes}");
    }
}
