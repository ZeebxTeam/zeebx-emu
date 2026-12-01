//! `ZWheelScene`: a 3D scene of the user's Z-Wheel — the stage or a game's slide — drawn live.
//!
//! The scene's files come from the Z-Wheel package through [`emu_core::Core::zwheel_asset`]:
//! Zeebx ships none of them. They are read with `zeebx::video::qx` and drawn by its
//! `SceneRenderer` in the offscreen context the game rasterizer uses, which Qt Quick shares; the
//! texture goes on screen through `FrameItem`, without coming back to the CPU, composited over
//! whatever is behind the item.
//!
//! QML sets `folder` (relative to the Z-Wheel's module folder, empty for its root), `model` and
//! `animation`, and calls `advance(seconds)` every frame while the item is visible. The scene is
//! (re)loaded on the first `advance` after any of the three changes.
//!
//! The QML type is declared in [`super::bridge`]: it derives from `FrameItem` like `GameScreen`,
//! and two bridges declaring that base each emit its casts, which the linker refuses.

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QRectF, QString};

use zeebx::video::qx::{Animation, Camera, Model, SceneRenderer, Texture};

use super::bridge::qobject::ZWheelScene;
use super::bridge::qobject as gl;
use super::emu_core;

pub struct ZWheelSceneRust {
    pub(crate) folder: QString,
    pub(crate) model: QString,
    pub(crate) animation: QString,
    pub(crate) fps: f64,
    pub(crate) playing: bool,
    pub(crate) yaw: f64,
    pub(crate) pitch: f64,
    pub(crate) zoom: f64,
    pub(crate) pixel_ratio: f64,
    pub(crate) ready: bool,
    pub(crate) error: QString,
    pub(crate) frames: i32,
    /// What `renderer` was loaded from; reloaded when the properties differ.
    pub(crate) loaded: Option<(String, String, String)>,
    pub(crate) renderer: Option<SceneRenderer>,
    /// Seconds into the animation.
    pub(crate) time: f64,
    /// What was last drawn: the frame, the size and the camera. Nothing changed, nothing drawn.
    pub(crate) drawn: Option<(usize, (i32, i32), [u32; 3])>,
}

impl Default for ZWheelSceneRust {
    fn default() -> Self {
        let camera = Camera::default();
        Self {
            folder: QString::default(),
            model: QString::default(),
            animation: QString::default(),
            fps: 30.0,
            playing: true,
            yaw: f64::from(camera.yaw),
            pitch: f64::from(camera.pitch),
            zoom: f64::from(camera.zoom),
            pixel_ratio: 1.0,
            ready: false,
            error: QString::default(),
            frames: 0,
            loaded: None,
            renderer: None,
            time: 0.0,
            drawn: None,
        }
    }
}

impl Drop for ZWheelSceneRust {
    /// The GPU objects die in the context that made them.
    fn drop(&mut self) {
        if let Some(renderer) = self.renderer.take() {
            let current = gl::gl_make_current();
            drop(renderer);
            if current {
                gl::gl_done_current();
            }
        }
    }
}

impl cxx_qt::Initialize for ZWheelScene {
    fn initialize(self: Pin<&mut Self>) {}
}

impl ZWheelScene {
    pub fn advance(mut self: Pin<&mut Self>, seconds: f64) {
        let wanted = (
            self.rust().folder.to_string(),
            self.rust().model.to_string(),
            self.rust().animation.to_string(),
        );
        if self.rust().loaded.as_ref() != Some(&wanted) {
            self.as_mut().load(wanted);
        }
        if self.rust().renderer.is_none() {
            return;
        }
        if self.rust().playing && seconds.is_finite() && seconds > 0.0 {
            // Never more than a tenth of a second at once: a stall is not a jump in the scene.
            let step = seconds.min(0.1);
            self.as_mut().rust_mut().time += step;
        }
        let size = self.size();
        let ratio = self.rust().pixel_ratio.clamp(0.5, 4.0);
        let pixels = (
            (size.width() * ratio).round() as i32,
            (size.height() * ratio).round() as i32,
        );
        if pixels.0 < 1 || pixels.1 < 1 {
            return;
        }
        let rust = self.rust();
        let frame = (rust.time * rust.fps.max(0.0)).floor() as usize;
        let camera = Camera {
            yaw: rust.yaw as f32,
            pitch: rust.pitch as f32,
            zoom: rust.zoom as f32,
        };
        let key = (
            frame % rust.renderer.as_ref().map_or(1, SceneRenderer::frames),
            pixels,
            [camera.yaw.to_bits(), camera.pitch.to_bits(), camera.zoom.to_bits()],
        );
        if rust.drawn == Some(key) {
            return;
        }
        if !gl::gl_make_current() {
            return;
        }
        let texture = {
            let mut rust = self.as_mut().rust_mut();
            let renderer = rust.renderer.as_mut().unwrap();
            unsafe { renderer.render(frame, pixels, camera) }
        };
        gl::gl_done_current();
        match texture {
            Some(texture) => {
                self.as_mut().rust_mut().drawn = Some(key);
                let dest = QRectF::new(0.0, 0.0, size.width(), size.height());
                self.as_mut().show_scene_texture(texture.0.get(), dest);
            }
            None => {
                self.as_mut().set_error(QString::from("the scene could not be drawn"));
                self.as_mut().set_ready(false);
            }
        }
    }

    fn load(mut self: Pin<&mut Self>, wanted: (String, String, String)) {
        // The old scene goes first, in its context.
        if let Some(renderer) = self.as_mut().rust_mut().renderer.take() {
            let current = gl::gl_make_current();
            drop(renderer);
            if current {
                gl::gl_done_current();
            }
        }
        self.as_mut().rust_mut().loaded = Some(wanted.clone());
        self.as_mut().rust_mut().drawn = None;
        self.as_mut().rust_mut().time = 0.0;
        self.as_mut().clear();
        let (folder, model, animation) = wanted;
        let result = if model.is_empty() {
            Ok(None)
        } else {
            build(&folder, &model, &animation).map(Some)
        };
        match result {
            Ok(Some((renderer, frames))) => {
                self.as_mut().rust_mut().renderer = Some(renderer);
                self.as_mut().set_frames(frames as i32);
                self.as_mut().set_error(QString::default());
                self.as_mut().set_ready(true);
            }
            Ok(None) => {
                self.as_mut().set_frames(0);
                self.as_mut().set_error(QString::default());
                self.as_mut().set_ready(false);
            }
            Err(error) => {
                eprintln!("Z-Wheel scene {folder}/{model}: {error}");
                self.as_mut().set_frames(0);
                self.as_mut().set_error(QString::from(&error));
                self.as_mut().set_ready(false);
            }
        }
    }
}

/// Reads the scene from the Z-Wheel and uploads it.
fn build(folder: &str, model: &str, animation: &str) -> Result<(SceneRenderer, usize), String> {
    let read = |name: &str| -> Option<Vec<u8>> {
        let relative = match folder.trim_matches('/') {
            "" => name.to_string(),
            folder => format!("{folder}/{name}"),
        };
        let path = emu_core::with(|core| core.zwheel_asset(&relative))?;
        std::fs::read(path).ok()
    };
    let model = Model::parse(&read(model).ok_or("the model is not in the Z-Wheel")?)
        .map_err(|error| error.to_string())?;
    let animation = match animation.is_empty() {
        true => None,
        false => Some(
            Animation::parse(&read(animation).ok_or("the animation is not in the Z-Wheel")?)
                .map_err(|error| error.to_string())?,
        ),
    };
    // A missing or unreadable texture leaves its materials untextured instead of losing the scene.
    let textures: Vec<Option<Texture>> = model
        .textures
        .iter()
        .map(|name| Texture::parse(&read(name)?).ok())
        .collect();
    let context = emu_core::with(|core| core.gl_context()).ok_or("no GPU context")?;
    if !gl::gl_make_current() {
        return Err("the GPU context did not become current".into());
    }
    let renderer = unsafe { SceneRenderer::new(context, model, animation, textures) };
    gl::gl_done_current();
    let renderer = renderer?;
    let frames = renderer.frames();
    Ok((renderer, frames))
}
