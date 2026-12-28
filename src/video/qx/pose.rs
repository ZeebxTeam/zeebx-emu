//! Where each node of a model is, at rest or at a frame of an animation.
//!
//! QX multiplies **row** vectors: `p' = p · M`, with the rows `rx, ry, rz` (the rotation) and `rl`
//! (the translation) — read off `QXFMatrix_MulVector`, `x' = px·rx.x + py·ry.x + pz·rz.x + rl.x`.
//! The composition is `L_ApplyAnimDataToHierarchy`'s:
//!
//! ```text
//! local = [R(q) | key translation] · [I | node translation]   p_parent = p·R(q) + t_key + t_node
//! world = local · world(parent)                                 the root: world = local
//! ```
//!
//! The 3×3 and 4×3 matrices each node carries in the file are not used: the first is the
//! identity in every file and the second is recomputed by the engine.

use super::{Animation, Model};

/// A QX transform: three rotation rows and the translation row, for row vectors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    pub rows: [[f32; 3]; 3],
    pub translation: [f32; 3],
}

impl Matrix {
    pub const IDENTITY: Self = Self {
        rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [0.0; 3],
    };

    /// The rotation of `QXFQuaternion_SetVectors`, `[x, y, z, w]`.
    ///
    /// Its rows are the columns of the textbook matrix: used as rows here, they turn the same way
    /// the engine does. **A column-vector API (Qt's `QQuaternion`, glm) must rotate by the
    /// conjugate**, `(w, -x, -y, -z)` — with the quaternion as it is, Resident Evil 4's Leon raises
    /// the wrong arm and the pistol floats away from his hand.
    pub fn rotation([x, y, z, w]: [f32; 4]) -> Self {
        let norm = x * x + y * y + z * z + w * w;
        let s = if norm > 0.0 { 2.0 / norm } else { 0.0 };
        Self {
            rows: [
                [1.0 - s * (y * y + z * z), s * (x * y - w * z), s * (x * z + w * y)],
                [s * (x * y + w * z), 1.0 - s * (x * x + z * z), s * (y * z - w * x)],
                [s * (x * z - w * y), s * (y * z + w * x), 1.0 - s * (x * x + y * y)],
            ],
            translation: [0.0; 3],
        }
    }

    /// `p · self`.
    pub fn apply(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        self.rotate([x, y, z]).map_index(|axis, value| value + self.translation[axis])
    }

    /// `p · self` without the translation: for normals, the rotation being orthonormal.
    pub fn rotate(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let [rx, ry, rz] = self.rows;
        [
            x * rx[0] + y * ry[0] + z * rz[0],
            x * rx[1] + y * ry[1] + z * rz[1],
            x * rx[2] + y * ry[2] + z * rz[2],
        ]
    }

    /// `self · then`: first this, then `then`.
    pub fn then(&self, then: &Self) -> Self {
        Self {
            rows: self.rows.map(|row| then.rotate(row)),
            translation: then.apply(self.translation),
        }
    }

    /// The same transform as a column-major 4×4 for a column-vector API — what
    /// `glUniformMatrix4fv` takes without transposing.
    ///
    /// A row-vector matrix is the transpose of the column-vector one, so its rows, laid one after
    /// the other, are the columns.
    pub fn to_column_major(&self) -> [f32; 16] {
        let [rx, ry, rz] = self.rows;
        let t = self.translation;
        [
            rx[0], rx[1], rx[2], 0.0, //
            ry[0], ry[1], ry[2], 0.0, //
            rz[0], rz[1], rz[2], 0.0, //
            t[0], t[1], t[2], 1.0,
        ]
    }
}

trait MapIndex {
    fn map_index(self, f: impl Fn(usize, f32) -> f32) -> Self;
}

impl MapIndex for [f32; 3] {
    fn map_index(self, f: impl Fn(usize, f32) -> f32) -> Self {
        [f(0, self[0]), f(1, self[1]), f(2, self[2])]
    }
}

/// The world matrix of each node of `model`, at rest or at `frame` of `animation`.
///
/// An animation made for another model — another number of nodes — is ignored and the model
/// stands at rest: the animation addresses the nodes by index, and on another tree it would
/// tear the model apart. `frame` past the end holds the last one.
pub fn pose(model: &Model, animation: Option<(&Animation, usize)>) -> Vec<Matrix> {
    let animation = animation.filter(|(animation, _)| animation.nodes() == model.nodes.len());
    let mut world: Vec<Matrix> = Vec::with_capacity(model.nodes.len());
    for (index, node) in model.nodes.iter().enumerate() {
        let key = animation.and_then(|(animation, frame)| {
            animation.key(index, frame.min(animation.frames().saturating_sub(1)))
        });
        let mut local = key.map_or(Matrix::IDENTITY, |key| Matrix::rotation(key.rotation));
        let moved = key.map_or([0.0; 3], |key| key.translation);
        local.translation = [0, 1, 2].map(|axis| moved[axis] + node.translation[axis]);
        // The parent is always earlier in the list: the tree is breadth first.
        let matrix = match node.parent {
            Some(parent) => local.then(&world[parent]),
            None => local,
        };
        world.push(matrix);
    }
    world
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5)
    }

    #[test]
    fn a_quarter_turn_about_z_turns_the_way_the_engine_does() {
        // QX's rows for the textbook quaternion of +90° about Z: x goes to -y in row-vector form,
        // which is +90° in the column-vector convention applied with the conjugate.
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let turn = Matrix::rotation([0.0, 0.0, half, half]);
        assert!(close(turn.apply([1.0, 0.0, 0.0]), [0.0, -1.0, 0.0]));
        assert!(close(turn.apply([0.0, 1.0, 0.0]), [1.0, 0.0, 0.0]));
    }

    #[test]
    fn a_child_is_carried_by_its_parent() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let mut parent = Matrix::rotation([0.0, 0.0, half, half]);
        parent.translation = [10.0, 0.0, 0.0];
        let mut child = Matrix::IDENTITY;
        child.translation = [1.0, 0.0, 0.0];
        let world = child.then(&parent);
        // The child's origin: one unit along the parent's turned x, then the parent's offset.
        assert!(close(world.apply([0.0; 3]), [10.0, -1.0, 0.0]));
        let columns = world.to_column_major();
        assert!(close([columns[12], columns[13], columns[14]], [10.0, -1.0, 0.0]));
    }
}
