//! QXEngine's files: `.qxt` textures, `.qxm` models and `.qxa` animations.
//!
//! QXEngine is Qualcomm's 3D engine in the Zeebo SDK. The Z-Wheel's stage and the slides of its
//! wheel are made of these files, and inside the emulator the Z-Wheel's own copy of the engine
//! reads and draws them. This module reads them **outside** the emulator, so an interface can draw
//! the same scenes itself.
//!
//! The files are the engine's C structs written out in declaration order, so the layouts come
//! from the SDK's headers (`QXEngine/Base/QXModel.h`, `QXMeshData.h`, `QXMaterials.h`,
//! `QXMeshHierarchy.h`, `QXAnimation.h`, `QXTexture.h`). Where a header does not settle a
//! convention — the order of the index tables, how a pose is composed, which way a quaternion
//! turns — it was settled by disassembling `libqxbase_android.a`. Every QX file of the Z-Wheel
//! package and of the SDK samples (30 models, 33 animations, 147 textures) is read to its last
//! byte by these rules.
//!
//! Two conventions run through all three formats:
//!
//! - **Fixed point.** Positions, UVs, quaternions and translations are signed 16.16.
//! - **Pointer slots.** Where the struct held a pointer, the file has `PTRD` if it was set and
//!   zero if it was null. They are not offsets: the engine reads the blocks in a fixed order and
//!   writes their addresses over the slots. Here they only say whether a block follows.

mod animation;
mod model;
mod pose;
mod reader;
#[cfg(feature = "gl")]
mod render;
mod texture;

pub use animation::{Animation, Key, MaterialAnimation, MaterialTrack};
pub use model::{Group, Material, Mesh, Model, Node, Primitive};
pub use pose::{Matrix, pose};
pub use texture::{Format, Level, Texture};
#[cfg(feature = "gl")]
pub use render::{Camera, SceneRenderer};

/// Why a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The file ends before `at`.
    Truncated { at: usize },
    /// Not a QX file of the expected kind.
    Signature,
    /// An archive version other than 40, the only one the SDK writes.
    Version(u32),
    /// A pointer slot at `at` holds neither `PTRD` nor zero: the reading lost its place.
    Pointer { at: usize },
    /// A feature that no known file uses, and that was therefore never checked.
    Unsupported(&'static str),
    /// The file contradicts itself: a size, a count or an index that does not add up.
    Invalid(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated { at } => write!(f, "the file ends before byte {at}"),
            Self::Signature => write!(f, "not a QX file of this kind"),
            Self::Version(version) => write!(f, "QX archive version {version}, expected 40"),
            Self::Pointer { at } => write!(f, "byte {at} is not a pointer slot"),
            Self::Unsupported(what) => write!(f, "unsupported: {what}"),
            Self::Invalid(what) => write!(f, "{what}"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod real_files;
