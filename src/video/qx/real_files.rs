//! Every QX file of a real Z-Wheel package, read whole.
//!
//! `ZEEBX_Z_WHEEL=<folder or zip> cargo test --release --lib qx::real_files -- --ignored`. With
//! `ZEEBX_QX_SDK=<folder>` the SDK's samples under it are read too.

use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;

use super::{Animation, Model, Texture, pose};

/// Every `.qxt`, `.qxm` and `.qxa` under `path`, by lowercase relative path.
fn files(path: &str) -> HashMap<String, Vec<u8>> {
    let path = PathBuf::from(path);
    let is_qx = |name: &str| {
        let name = name.to_ascii_lowercase();
        [".qxt", ".qxm", ".qxa"].iter().any(|ext| name.ends_with(ext))
    };
    let mut found = HashMap::new();
    if path.is_dir() {
        let mut pending = vec![path.clone()];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let entry = entry.path();
                if entry.is_dir() {
                    pending.push(entry);
                } else if is_qx(&entry.to_string_lossy()) {
                    let relative = entry.strip_prefix(&path).unwrap().to_string_lossy();
                    let relative = relative.replace('\\', "/").to_ascii_lowercase();
                    found.insert(relative, std::fs::read(&entry).unwrap());
                }
            }
        }
    } else {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let Ok(name) = entry.name().map(|name| name.to_ascii_lowercase()) else {
                continue;
            };
            if entry.is_file() && is_qx(&name) {
                let mut data = Vec::new();
                entry.read_to_end(&mut data).unwrap();
                found.insert(name, data);
            }
        }
    }
    found
}

fn read_all(files: &HashMap<String, Vec<u8>>) -> (usize, usize, usize) {
    let (mut textures, mut models, mut animations) = (0, 0, 0);
    let mut failures = Vec::new();
    for (name, data) in files {
        let result = match name.rsplit('.').next() {
            Some("qxt") => Texture::parse(data).map(|_| textures += 1),
            Some("qxm") => Model::parse(data).map(|_| models += 1),
            Some("qxa") => Animation::parse(data).map(|_| animations += 1),
            _ => continue,
        };
        if let Err(error) = result {
            failures.push(format!("{name}: {error}"));
        }
    }
    failures.sort();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    (textures, models, animations)
}

#[test]
#[ignore]
fn every_qx_file_of_the_z_wheel_is_read_whole() {
    let files = files(&std::env::var("ZEEBX_Z_WHEEL").expect("ZEEBX_Z_WHEEL"));
    let (textures, models, animations) = read_all(&files);
    println!("{textures} textures, {models} models, {animations} animations");
    assert!(models >= 16 && animations >= 16 && textures >= 100);

    // Each scene: the animation fits its model, the model's textures are in its folder, and every
    // pose of every frame is finite.
    let mut scenes = 0;
    for (name, data) in &files {
        let Some(folder) = name.strip_suffix("slidemodel.qxm").or(name.strip_suffix("stage_top_model.qxm"))
        else {
            continue;
        };
        let model = Model::parse(data).unwrap();
        let animation_name = match name.ends_with("slidemodel.qxm") {
            true => format!("{folder}slideanim.qxa"),
            false => format!("{folder}stage_top_anim.qxa"),
        };
        let animation = Animation::parse(&files[&animation_name]).unwrap();
        assert_eq!(animation.nodes(), model.nodes.len(), "{name}");
        for texture in &model.textures {
            let path = format!("{folder}{}", texture.to_ascii_lowercase());
            assert!(files.contains_key(&path), "{name} names {texture}, not in its folder");
        }
        for frame in 0..animation.frames() {
            let world = pose(&model, Some((&animation, frame)));
            assert!(
                world.iter().all(|m| m.rows.iter().flatten().chain(&m.translation).all(|v| v.is_finite())),
                "{name} at frame {frame}"
            );
        }
        for material in &model.materials {
            let Some(mesh) = &material.mesh else { continue };
            assert!(mesh.uvs.iter().all(|set| set.len() == mesh.positions.len()));
            assert!(mesh.groups.iter().all(|group| !mesh.triangles(group).is_empty() || group.indices.is_empty()));
        }
        scenes += 1;
    }
    println!("{scenes} scenes");
    // The stage and the 16 slides of the 2011 package.
    assert!(scenes >= 17, "{scenes}");
}

#[test]
#[ignore]
fn every_qx_sample_of_the_sdk_is_read_whole() {
    let Ok(sdk) = std::env::var("ZEEBX_QX_SDK") else {
        return;
    };
    let (textures, models, animations) = read_all(&files(&sdk));
    println!("{textures} textures, {models} models, {animations} animations");
}

/// Resident Evil 4's slide at frame 40 — Leon aiming — lands where the reference renderer of the
/// format notes puts it, the one whose pictures were checked by eye. Its numbers: 18078 indices,
/// world box (-6.2111, -0.0717, -12.8607) to (36.3316, 15.4925, 200.9105).
#[test]
#[ignore]
fn leon_aims_where_the_reference_renderer_puts_him() {
    let files = files(&std::env::var("ZEEBX_Z_WHEEL").expect("ZEEBX_Z_WHEEL"));
    let find = |suffix: &str| {
        files.iter().find(|(name, _)| name.ends_with(suffix)).map(|(_, data)| data).unwrap()
    };
    let model = Model::parse(find("stage_slides/50083/slidemodel.qxm")).unwrap();
    let animation = Animation::parse(find("stage_slides/50083/slideanim.qxa")).unwrap();
    let world = pose(&model, Some((&animation, 40)));
    let (mut low, mut high, mut count) = ([f32::MAX; 3], [f32::MIN; 3], 0);
    for mesh in model.materials.iter().filter_map(|material| material.mesh.as_ref()) {
        for group in &mesh.groups {
            for &index in &group.indices {
                let point = world[group.node].apply(mesh.positions[usize::from(index)]);
                for axis in 0..3 {
                    low[axis] = low[axis].min(point[axis]);
                    high[axis] = high[axis].max(point[axis]);
                }
                count += 1;
            }
        }
    }
    let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2e-3);
    assert_eq!(count, 18078);
    assert!(close(low, [-6.2111, -0.0717, -12.8607]), "{low:?}");
    assert!(close(high, [36.3316, 15.4925, 200.9105]), "{high:?}");
}
