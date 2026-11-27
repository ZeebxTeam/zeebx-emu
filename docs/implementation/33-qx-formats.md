# 33 — QXEngine files (`.qxt`, `.qxm`, `.qxa`)

The Z-Wheel's 3D stage and the slides of its featured games are QXEngine files. This is their
format, as far as the Z-Wheel needs it. The reader is [`src/video/qx/`](../../src/video/qx/mod.rs)
and the renderer the HTPC uses is `src/video/qx/render.rs`, shown in QML by `ZWheelScene`
(`frontends/qt-core/src/zwheel_scene.rs`).

To check the reader against a real package:

```bash
ZEEBX_Z_WHEEL=<folder or zip> ZEEBX_QX_SDK=<QX SDK folder> \
  cargo test --release --locked -p zeebx --lib -- qx --include-ignored
```

## Sources of evidence

1. **The engine's own headers.** The QXEngine SDK (`QXBinaryDistribInstaller.msi`), once extracted,
   has them in `QX/QXEngine/Base/*.h`. The headers that matter here are `QXModel.h`, `QXMeshData.h`, `QXMeshDataConvergence.h`, `QXMaterials.h`,
   `QXMeshHierarchy.h`, `QXAnimation.h`, `QXTexture.h` and `QXBaseInclude.h`. The binary files are
   **serialized dumps of these C structs, in declaration order**. A non-NULL pointer is replaced by
   the stamp `PTRD` and a NULL pointer stays `0`. Each pointed-to block follows in a fixed order.
2. **Disassembly** of `libqxbase_android.a` (ARMv5 ELF with symbols, in `QX/build/lib`), done with
   `arm-none-eabi-objdump`. It settles the matrix, quaternion and animation-index conventions.
3. **Exhaustive parsing.** Every unique sample on disk parses to the exact end of the file: 30
   `.qxm`, 33 `.qxa` and 147 `.qxt`. That is all the Z-Wheel files plus the SDK samples. The
   Z-Wheel ships no `.qxp` (particle) files.
4. **Visual checks.** Textures were decoded to PNG. Models were rendered with a small software
   rasterizer written for the purpose, in their rest pose and in animated frames, and the results look correct: the CTR
   kart, Leon aiming a pistol, the Foot Camp pitch, the Zenonia swordsman and the store's notice
   panel.

Confidence levels: **C** = confirmed (exact parse of every file, the headers, or the disassembly),
**L** = likely (consistent with the data but not proven), **U** = unknown.

Common rules:

* Everything is little-endian, and every block is padded to a 4-byte boundary.
* `fx` is signed 16.16 fixed point (`QXfixed`). To get a float, divide by 65536. **C**
* A pointer slot holds `0x44525450` (`"PTRD"`, `QX_BINCOMPATIBLE_PTR_STAMP`) when the pointer was
  non-NULL at export time, and `0` when it was NULL. The loader walks the stream sequentially and
  patches each slot with the address of the block it is consuming. A parser only needs the slots
  as **presence flags**. Arrays of pointers (`m_dMaterials`, `m_dRenderGroups`, `m_ppMatAnim`)
  are written as one zero `u32` per element before the elements themselves. **C**

## Archive header (all three types), 12 bytes

| off | type | value | conf |
|---|---|---|---|
| 0 | u32 | `0x00005851` = `"QX\0\0"` (`QX_ARCHIVE_STAMP`) | C |
| 4 | u32 | type stamp: `"QXT\0"`, `"QXM\0"` or `"QXA\0"` | C |
| 8 | u32 | `0x01240028`. The low 16 bits are the archive version, 40 (`QX_ARCHIVE_VERSION`). The high bits are the data config: `0x004` = UVs are fixed-point, `0x020` = normals are `short`, `0x100` = vertex colours are bytes. The bit values come from `QXMeshDataConvergence.h` and match the data. | C (version) / L (bit meaning) |

The geometry block inside a `.qxm` has its own stamp, `"BIR\0"` (`QX_MESH_STAMP`).

---

## 1. `.qxt` — texture

The header is the archive header followed by `struct QXTexture` (28 bytes), 40 bytes in total.

| off | field | notes | conf |
|---|---|---|---|
| 12 | `m_width` u32 | Need not be a power of two (`easel_corrida_aerea_091117.qxt` is 335×474) | C |
| 16 | `m_height` u32 | | C |
| 20 | `m_imgType` u32 | the format, see the next table | C |
| 24 | `m_loadedID` u32 | always 0 (runtime GL name) | C |
| 28 | `m_pImgData` | always **0**, even though pixels follow | C |
| 32 | `m_imgFlags` u32 | see the flags table | C |
| 36 | `m_pExtension` | 0 | C |
| 40 | pixel data | level 0, then the mips | C |

Formats (`QXTexture.h`). The four marked **seen** are the ones that occur in the files.

| id | format | bytes per level | seen |
|---|---|---|---|
| 1 | R8G8B8, rows written top to bottom, **no row padding** (a 2×2 image is 12 bytes) | w·h·3 | yes (C) |
| 2 | **R8G8B8A8**, byte order R,G,B,A | w·h·4 | yes (C: sizes, header name and images) |
| 3/4/5 | R5G6B5, R5G5B5A1, R4G4B4A4 | w·h·2 (L) | no |
| 6–0xB | paletted 4/8-bit (565/5551/4444). Palette layout unknown. | U | no |
| 0xC | ATITC RGB (`GL_ATC_RGB_AMD`), 8-byte blocks | ceil(w/4)·ceil(h/4)·8 | yes (C) |
| 0xD | ATITC RGBA with **explicit** alpha (`GL_ATC_RGBA_EXPLICIT_ALPHA_AMD`), 16-byte blocks | ceil(w/4)·ceil(h/4)·16 | yes (C) |

Flags:

| bit | meaning |
|---|---|
| `0x1` | `QX_TEXTURE_ALPHA` |
| `0x10` | `ALPHA_CUTOFF`: alpha test |
| `0x20` | `TRANSLUCENCY`: blend |
| `0x100` | `FILTER_NEAREST` (otherwise linear) |
| `0x1000` | `WRAP_CLAMP` (otherwise repeat) |
| `0x10000` | `MIPMAPS_PRESENT` |
| `0x40000` | `IS_NORMALMAP` |

Seen in the files: `0`, `0x10`, `0x10000`, `0x10010`, `0x10020`, `0x40000` and `0x50000`.

**Mips (C).** When `0x10000` is set, levels follow from largest to smallest. Each dimension
becomes `max(1, d/2)`, down to 1×1. A compressed level smaller than 4×4 still takes one whole
block (8 or 16 bytes). With this rule, all 147 files are consumed exactly. One exception:
`stage_stage_map.qxt` has 2 trailing bytes, which can be ignored.

**ATITC block layout (C).** This is the decoder already in `src/video/atc.rs`.

* A colour block is 8 bytes: `c0: u16`, `c1: u16`, then `idx: u32` (2 bits per texel, texel
  `i = y*4+x` at `idx >> 2i`).
  * `c0` is RGB555 (R in bits 10–14) and bit 15 is the mode bit. `c1` is RGB565.
  * Mode 0: the palette is `c0`, `(5c0+3c1)/8`, `(3c0+5c1)/8`, `c1`.
  * Mode 1: the palette is black, `c0 − c1/4`, `c0`, `c1`.
* In format 0xD, an 8-byte alpha block comes **first**: 64 bits, 4 bits per texel in the same
  order, then the 8-byte colour block.
* Checked visually: `bg2.qxt`'s alpha mask is clean with the explicit decode and noisy with a
  DXT5-style interpolated decode. The emulator's GL path also receives `0x8C93` for these
  textures.

**Orientation (C).** QX uploads the rows as they are stored. A UV with v=0 samples the **first
stored row**, which is the top of the image as decoded. Rendering with v flipped puts the
characters' faces on the wrong places.

---

## 2. `.qxm` — model

The serialization order is fixed. Every Z-Wheel file and every SDK sample checks out, including
the section sizes.

```
ArchiveHeader                                      12
QXModelResources                                   12 + 24*n
QXModel                                            32        <- "base"; section offsets are relative to it
model memory info                                  20
QXHierarchyNode[nNodes]                            156 each
QXHierarchyNodeMetaInfo[nNodes]                    16 each   (only if QXModel.pNodeInfo == PTRD)
u32 material pointer slots[nMaterials]             (zeros)
QXMaterial[nMaterials]                             68 each
for each material whose pRenderMesh == PTRD, in material order:
    QXRenderMesh                                   80
    u32 group pointer slots[nRenderGroups]         (zeros)
    QXIndexArray[nRenderGroups]                    24 each
    QXTangentBasis[nVertices]                      24 each   (only if dTangentBasis == PTRD)
for each such mesh, in the same order:             -- "geometry section"
    QXSerializedMesh                               16  ("BIR\0", size, PTRD, 0)
    u16 indices per group (each group padded to 4)
    positions   nV * 3 fx
    normals     nV * 3 i16  (/32767), padded to 4
    UVs         nUVSets * nV * 2 fx      (set-major: all of set 0, then set 1)
    colours     nV * 4 u8                (only if the colour stream slot == PTRD)
    effect      nV * numElemsPerEffectEntry fx   (stream slot 4)
    effect2     same                             (stream slot 5, gloss)
```

### QXModelResources (texture list) — at 0x0C

| off | field | conf |
|---|---|---|
| +0 | `size` u32 = 12 + 24·n (it counts its own header) | C |
| +4 | `nResourceRefs` u32 | C |
| +8 | ptr (PTRD) | C |
| +12 | n × `char[24]` NUL-padded file names (`QX_MAX_FILENAME_LEN`). The case does not always match the file on disk (`Wheel_t.qxt` vs `wheel_t.qxt`), so look them up case-insensitively. | C |

### QXModel (32 bytes) and memory info (20 bytes)

| off (from base) | field | conf |
|---|---|---|
| 0 | `m_flags` u32: always `0x1011` (runtime ACTIVE, VIS_DIRTY and DIST_DIRTY bits) | C |
| 4 | `m_nMaterials` u16, then u16 padding (0) | C |
| 8 | `m_nHierarchyNodes` u32 | C |
| 12 | ptr `m_dMaterials` (PTRD) | C |
| 16 | ptr `m_pRoot` (PTRD) | C |
| 20 | ptr `m_pNodeInfo`: PTRD means the node-name block is present. That is so in the QCastle/MeshBuddy samples, but never in a Z-Wheel file. | C |
| 24 | `m_modelMemoryInfo`: 0 | C |
| 28 | `m_pExtension`: 0 | C |
| 32 | u32: always 0 | U |
| 36 | u32: total model bytes = file size − base | C |
| 40 | u32: hierarchy section size, which is also the offset of the material-slot array from base. It includes the meta info. | C |
| 44 | u32: material section size = 4·nMat + 68·nMat | C |
| 48 | u32: render-mesh section size (includes groups and tangents) | C |

The rest of the file is the geometry section: total − (40) − (44) − (48), which equals the sum of
the `BIR` sizes. **C**

### QXHierarchyNode (156 bytes) — a breadth-first tree, root = node 0

| off | field | notes | conf |
|---|---|---|---|
| 0 | `m_firstChildOffset` u32 | **relative** to this node's index. The children are `i+fco … i+fco+nChildren−1`. | C |
| 4 | `m_parentID` u32 | absolute index; 0 for the root | C |
| 8 | `m_nChildren` u32 | | C |
| 12 | `m_localTrans` 3 fx | translation relative to the parent: the joint/pivot position | C |
| 24 | `m_globalM` 12 fx | rows rx, ry, rz, rl. In the file it equals `[I | localTrans]` and is **not** accumulated. The runtime recomputes it. | C |
| 72 | `m_localM` 9 fx | 3×3, identity in **every** file. The engine ignores it, see the pose section. | C |
| 108 | `m_bound` 6 fx | AABB min, max, in the node's local space, of the geometry attached to it | C (matches mesh bboxes) |
| 132 | `m_sphereBound` 4 fx | centre + radius, node-local | C |
| 148 | `m_distToCamera` | 0 | C |
| 152 | `m_flags` u32 | `0x1011` | C |

`QXHierarchyNodeMetaInfo` (16 bytes) is `char[12]` (the **last** 12 characters of the Maya node
name, for example `_L_shoulder`) followed by a `u32` name hash (`QXString_Hash`). **C** for the
layout; the hash function is not reproduced here.

### QXMaterial (68 bytes)

`QX_FEATURE_GLOSS_MAPPING` is on, so there are 3 texture slots and `uvGlossScale` is present.

| off | field | notes | conf |
|---|---|---|---|
| 0 | `m_info` u32 | bit 0 = "child copy" (a copy of another material); parent id = `info >> 1`. Seen: 0 and 1. | C (layout) / L (use) |
| 4 | `m_textureID[3]` i32 | indexes into the resource list; −1 = none. Slot 0 = diffuse, slot 1 = effect (bump or layer), slot 2 = gloss | C |
| 16 | ptr `m_pRenderMesh` | PTRD means this material owns one render mesh in the render-mesh section | C |
| 20 | `m_ambient` u8 R,G,B,A | "glColor value for the verts". The A byte is 0 in the Z-Wheel files. | C (layout) |
| 24 | `m_incandescence` u8 | glow; 255 on the stage's roof-light material | C (layout) |
| 25 | `m_alpha` u8 | material transparency, for example 193 on a dummy | C |
| 26 | u16 padding | | C |
| 28 | `m_uvBias` 2 fx | UV offset; material animations can animate it | C (layout) |
| 36 | `m_uvGlossScale` 2 fx | | C |
| 44 | `m_flags` u32 | `0x1011` | C |
| 48 | `m_renderFlags` u32 | `0x1` receives lighting, `0x10` DIFFUSE, `0x20` INCANDESCENT, `0x40` GLOSS. The Z-Wheel uses `0x10` and `0x20`. | C (values) |
| 52 | `m_effectType` u32 | 0 none, 1 bump, `0x10` gloss, `0x100` layered texture. The Z-Wheel always has 0. | C |
| 56 | `m_effectProperties` i32 | layer and bump combine modes plus a ×2/×4 scale in the top nibble | C (layout) |
| 60 | `m_effectConstants` u32 | | C |
| 64 | `m_pExtension` | 0 | C |

### QXRenderMesh (80 bytes)

| off | field | notes | conf |
|---|---|---|---|
| 0 | `m_nRenderGroups` | 1–31 in the Z-Wheel files | C |
| 4 | `m_nVertices` | the vertex count shared by all groups of this mesh | C |
| 8 | `m_nUVSets` | 1 or 2. In the Z-Wheel a second set is a copy of the first, with effectType 0. | C |
| 12 | `m_meshType` | 0 = triangle list, 1 = triangle **strip**, 2 = full array, 4 = VBO, 8 = dynamic effect streams. The Z-Wheel uses 0 and 1 (slide 50087). | C (0 and 1 verified) |
| 16 | `m_numElemsPerEffectEntry` | 0, or 4 for bump meshes | C |
| 20 | ptr `m_dRenderGroups` | PTRD | C |
| 24 | ptr `m_dTangentBasis` | PTRD only on bump meshes (SDK samples) | C |
| 28 | `m_vertexStreams[0]`: 6 ptr slots | vertices, normals, UVs, colours, effect, effect2. The Z-Wheel has `PTRD PTRD PTRD 0 0 0`; slide 50087 also has colours. | C |
| 52 | `m_vertexStreams[1]`: 6 ptr slots | the app-side/VBO copy; always 0 in files | C |
| 76 | `m_pExtension` | 0 (the runtime VBO id) | C |

### QXIndexArray — a "render group" (24 bytes)

| off | field | notes | conf |
|---|---|---|---|
| 0 | `m_updateGroup` u32 | the **hierarchy node index** whose world matrix this group is drawn with (rigid skinning) | C |
| 4 | `m_arrayModeVertOffset` | always 0 | C (value) |
| 8 | `m_perRenderGroupFlags` | `1` = no back-face culling; always 0 here | C (value) |
| 12 | `m_nIndecies` u32 | | C |
| 16 | `m_dIndecies[2]` ptrs | `PTRD`, `0` | C |

Each group indexes into the **whole** vertex array of its mesh. A group usually owns a contiguous
range of vertices, but 442 of 33,881 vertices are referenced by groups on different nodes.
**Draw per group, with that group's node matrix**; do not pre-bake one node per vertex. Indices
are always below `nVertices`. **C**

**Strips (C):** with `meshType & 1`, each group's index list is one strip. Triangle k is
`(i[k], i[k+1], i[k+2])` for even k and `(i[k+1], i[k], i[k+2])` for odd k. Drop triangles with
repeated indices (the degenerate joins). With this rule, triangle winding agrees with the vertex
normals.

**Winding (C):** front faces are counter-clockwise in a right-handed, Y-up space. Of about 40.9k
Z-Wheel triangles, 99.5% agree with the vertex normals.

**Vertex data (C):**

* Positions are 16.16 in the **local space of the group's node**.
* Normals are int16/32767 and unit length.
* UVs are 16.16, almost always in [0,1]. A dummy material at node 0 uses −1…2.
* Colours are 4 bytes, assumed R,G,B,A (**L**; all 255 in the samples).
* `QXTangentBasis` is tangent(3 fx) followed by binormal(3 fx).

**Dummy mesh:** many slides have material 0 with no texture and 14 vertices at about 0.001 scale
on node 0. It renders as nothing.

---

## 3. `.qxa` — animation

```
ArchiveHeader                         12
QXAnimation                           64
u32 matAnim pointer slots[nMatAnims]  (zeros)
QXAnimNode[nHierarchyNodes]           16 each
u16 rotIdx[nFrames][nStreams]         frame-major
u16 transIdx[nFrames][nStreams]       then pad to 4
animData (animDataSize bytes):
    quaternions  (translationStreamOffset / 16) * {x,y,z,w fx}   (4 bytes each if compressed)
    translations ((animDataSize - translationStreamOffset) / 12) * {x,y,z fx}
[cameras, node flags]                 never present in any file; order not verified
for each material anim:
    QXMaterialAnim header             44  (materialID, nStreams, 8 ptr slots, ext)
    for each stream: QXMaterialModifier 20 (nKeys, type, PTRD idx, PTRD data, flags)
                     u32 idx[nKeys]   (hi16 = key frame, lo16 = element offset)
                     data nKeys * elemSize (type 1 ambient = 4, 2 incandescence = 1,
                                            3 alpha = 1, 4 uvBias = 8), pad to 4
```

| QXAnimation off | field | conf |
|---|---|---|
| 12 | `m_nFrames` | C |
| 16 | `m_nStreams`: the number of animated nodes | C |
| 20 | `m_nHierarchyNodes`: equals the model's node count, and the tree shape matches node by node | C |
| 24 | `m_animDataSize` | C |
| 28 | `m_translationStreamOffset`: the byte offset of the translations inside animData | C |
| 32 | `m_flags`: bit 0 = compressed 4-byte quaternions (`QXFQuaternion_DeCompress`; never seen) | C (flag) / U (codec) |
| 36,40,44 | ptrs pRoot, pIndexTables, pAnimData (PTRD) | C |
| 48 | `m_nMatAnims`, then ptr `m_ppMatAnim` at 52 | C |
| 56 | `m_nAnimatedCameras`, then ptr at 60: always 0 | C (value) |
| 64 | `m_nodeFlagDataSize`, then ptr at 68: always 0 | C (value) |
| 72 | `m_pExtension` | C |

`QXAnimNode` (16 bytes) has these fields:

* `m_keyFrameStreamID` i32: −1 means the node is not animated. Stream ids are **not** in node
  order.
* `m_nodeFlagKeyFrames` i32: −1.
* `m_nodeFlagStreamOffset` u32.
* `m_nChildren` u32.

All four are **C**. Node flags (visibility keys) exist in the header but appear in no file.

**Lookup (C, from `QXAnimation_GetHierarchyKeyFrameFromNodeID`):** for node `n` with stream `s`
at frame `f`:

* rotation index = `idx[f*nStreams + s]`
* translation index = `idx[nFrames*nStreams + f*nStreams + s]`
* quaternion = `data[16*ri]`
* translation = `data[transOff + 12*ti]`

Keyframes are **baked for every frame**, and identical keys are deduplicated. In the stage
animation, frames 24–30 all point back to quaternion 0. There is no interpolation in the
non-blended path: the app steps an integer frame. Quaternions are unit length (all 1.000) and may
flip sign between frames. Use the shortest path if you interpolate.

**Pose evaluation (C, from `L_ApplyAnimDataToHierarchy` and `L_SetlocalM`).** QX matrices are
row-vector style, `p' = p·M`, with rows rx, ry, rz and rl (translation). This was verified on
`QXFMatrix_MulVector`: `x' = px·rx.x + py·ry.x + pz·rz.x + rl.x`.

```
A      = [ R(q) | animT ]          (identity, 0 when the node has no stream)
B      = [ I    | localTrans ]
local  = A * B          => p_parent = p·R(q) + animT + localTrans
world  = local * parent.world      (root: world = local)
vertex_world = vertex_local · world[group.updateGroup]
```

* The animation translation is a **delta added to `localTrans`**. Its frame 0 value is (0,0,0)
  for almost every node.
* `m_localM` from the file is **ignored**, and so is the file's `m_globalM`.
* The rest pose (no animation) is the same formula with A = identity.

**Quaternion to matrix (C, from `QXFQuaternion_SetVectors`):**

```
s = 2/|q|^2
rx = (1 - s(yy+zz),  s(xy - wz),    s(xz + wy))
ry = (s(xy + wz),    1 - s(xx+zz),  s(yz - wx))
rz = (s(xz - wy),    s(yz + wx),    1 - s(xx+yy))
```

These are the rows of the textbook column-vector R(q), used as row vectors. **In a column-vector
API (Qt `QMatrix4x4` / `QQuaternion`, glm) rotate by the conjugate:
`QQuaternion(w, -x, -y, -z)`.** This was checked visually: with the conjugate, Leon (slide
50083) raises the wrong arm and the pistol floats away; with the formula above he aims correctly.

**Frame rate (U).** It is not stored anywhere. The SDK samples advance one animation frame per
app tick (`m_currFrame++`). Slide animations have 31–685 frames: the stage's curtain sweep is 31
frames, the CTR slide is 241. Measure the real rate in the emulator by counting the Z-Wheel's
frame steps per second; 30 fps is the obvious guess.

## 4. What the `PTRD` slots are (C)

`QX_BINCOMPATIBLE_PTR_STAMP = ((68<<24)|(82<<16)|(84<<8)|80)`, written by the exporter's
`STAMP_BINCOMPATIBLE_PTR(ptr)`: `PTRD` if the pointer was non-NULL, otherwise 0. They are not
offsets. The loader (`*_SerializeIn`) consumes the stream in order and writes the real addresses
over them. Consequences for a parser:

* Treat each slot as a "block present" boolean.
* Pointer arrays are serialized as zeros, one per element.
* `QXTexture.m_pImgData` is written as 0 even though the pixels follow, so do not trust it.

---

## What the renderer needs (Z-Wheel subset)

* **Formats.** Textures are RGB888, RGBA8888, ATC RGB and ATC explicit alpha. Meshes are
  triangle lists and strips, with positions, normals, 1–2 UV sets and optional RGBA8 colours. There
  is no tangent data, effect streams, material animation, camera or node flags.
* **Transforms.** The hierarchy is rigid: no skinning weights, one node matrix per render group.
  Animation is per-frame quaternion plus a translation delta on up to 51 nodes.
* **Material to GL state (L, not traced).**
  * Texture slot 0 is modulated by colour. The colour is the vertex colour if that stream exists,
    else `m_ambient`. 50087 has ambient (0,0,0) but white vertex colours.
  * Material `m_alpha` and the texture flags choose between the alpha test (`0x10`) and blending
    (`0x20`).
  * `renderFlags 0x20` (incandescent, with `m_incandescence`) marks the unlit/glowing stage light.
  * The exact `glTexEnv` and blend setup should be confirmed by tracing the Z-Wheel in the
    emulator (`zeebx session --trace=IGLES11`).
* **Not in the assets (U).** These are all Z-Wheel app code in `tectoy.mod`:
  * the camera (projection and view);
  * where each slide sits on the wheel, and its scale;
  * how the stage-top model combines with the slides;
  * the playback timing and the looping or hold of each animation;
  * the banner texture rotation on slide 50088;
  * `stage_background.bmp` and `transitions.png`.

  This is the main remaining unknown for a faithful HD Z-Wheel. The asset formats themselves are
  essentially solved.

## Open questions

1. Animation frame rate, and how the Z-Wheel sequences the slide animations. These come from the
   emulator or from `tectoy.mod`.
2. The Z-Wheel's camera and slide placement, which are not in the files.
3. The exact fixed-function state per material: TexEnv, blend, alpha-ref, lighting (on or off),
   and how `incandescence` is applied.
4. Memory-info word 0 (always 0) is unknown. The colour byte order is assumed RGBA.
5. Not needed by the Z-Wheel and therefore not validated:
   * compressed quaternions;
   * camera and node-flag blocks in `.qxa`;
   * paletted and 16-bit texture formats;
   * the meaning of effect stream contents (bump light vectors);
   * VBO (`meshType & 4`) files.
