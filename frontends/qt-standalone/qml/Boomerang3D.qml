import QtQuick

// A real 3D solid: the PNG's silhouette extruded to a slab, with the PNG on its
// top face. The accelerometer vector orients the slab; face up it lies flat on
// the table, not upright like a steering wheel.
Item {
    id: root

    /// The Boomerang-frame acceleration in g.
    property real ax: 0
    property real ay: 0
    property real az: 1

    onAxChanged: canvas.requestPaint()
    onAyChanged: canvas.requestPaint()
    onAzChanged: canvas.requestPaint()

    // Outline of assets/boomerang.png, normalized to [-1, 1] on its longest side.
    readonly property var contour: [
        [-0.0446, 0.3744], [0.0446, 0.3744], [0.1634, 0.3397], [0.5545, 0.1219],
        [0.9406, -0.0712], [0.9703, -0.1108], [0.9653, -0.185], [0.9406, -0.2741],
        [0.9059, -0.3385], [0.8713, -0.3682], [0.7673, -0.3583], [0.4257, -0.2543],
        [0.0941, -0.1256], [-0.0198, -0.1108], [-0.099, -0.1256], [-0.2822, -0.1949],
        [-0.6634, -0.3137], [-0.8366, -0.3583], [-0.896, -0.3533], [-0.9406, -0.289],
        [-0.9703, -0.1801], [-0.9703, -0.0959], [-0.9455, -0.0613], [-0.5545, 0.1368],
        [-0.5347, 0.2011], [-0.5, 0.2308], [-0.4406, 0.2358], [-0.4109, 0.216],
        [-0.3812, 0.2259], [-0.3614, 0.2853], [-0.3119, 0.3249], [-0.2624, 0.3249],
        [-0.2277, 0.3051], [-0.1436, 0.3496]
    ]

    Image {
        id: texture
        source: "qrc:/zeebx/boomerang.png"
        visible: false
        asynchronous: false
        onStatusChanged: canvas.requestPaint()
    }

    Canvas {
        id: canvas
        anchors.fill: parent
        onPaint: {
            var ctx = getContext("2d")
            ctx.setTransform(1, 0, 0, 1, 0, 0)
            ctx.clearRect(0, 0, width, height)

            var gx = root.ax, gy = root.ay, gz = root.az
            var gl = Math.sqrt(gx * gx + gy * gy + gz * gz)
            if (!(gl > 1e-4)) { gx = 0; gy = 0; gz = 1; gl = 1 }
            gx /= gl; gy /= gl; gz /= gl

            // Rotation taking the measured gravity vector to the face-up +Z axis.
            var kx = gy, ky = -gx, kz = 0
            var ks = Math.sqrt(kx * kx + ky * ky + kz * kz)
            var angle = 0
            var ax = 0, ay = 0, az = 0
            if (ks > 1e-6) {
                angle = Math.atan2(ks, gz)
                ax = kx / ks; ay = ky / ks; az = kz / ks
            } else if (gz < 0) {
                angle = Math.PI; ax = 1
            }
            var ca = Math.cos(angle), sa = Math.sin(angle)

            function rotate(vx, vy, vz) {
                if (angle === 0) return [vx, vy, vz]
                var dot = ax * vx + ay * vy + az * vz
                var cx = ay * vz - az * vy
                var cy = az * vx - ax * vz
                var cz = ax * vy - ay * vx
                return [
                    vx * ca + cx * sa + ax * dot * (1 - ca),
                    vy * ca + cy * sa + ay * dot * (1 - ca),
                    vz * ca + cz * sa + az * dot * (1 - ca)
                ]
            }

            var pitch = 55 * Math.PI / 180
            var cp = Math.cos(pitch), sp = Math.sin(pitch)
            var scale = Math.min(width, height) * 0.40
            var cx = width * 0.5, cy = height * 0.54

            function project(px, py, pz) {
                var q = rotate(px, py, pz)
                // Base layout: local X -> world X, local Y -> -world Z,
                // local Z -> world Y (up). The camera is pitched down to the table.
                var wx = q[0], wy = q[2], wz = -q[1]
                var yc = wy * cp - wz * sp
                return [cx + scale * wx, cy - scale * yc]
            }

            function worldNormal(nx, ny, nz) {
                var q = rotate(nx, ny, nz)
                return [q[0], q[2], -q[1]]
            }

            var half = 0.045
            var contour = root.contour
            var n = contour.length
            var top = [], bottom = []
            for (var i = 0; i < n; i++) {
                top.push(project(contour[i][0], contour[i][1], half))
                bottom.push(project(contour[i][0], contour[i][1], -half))
            }

            // Side walls, shaded by their normal. The top face is drawn last and hides the
            // far walls.
            var light = [0.35, 0.75, 0.55]
            var ll = Math.sqrt(light[0] * light[0] + light[1] * light[1] + light[2] * light[2])
            light[0] /= ll; light[1] /= ll; light[2] /= ll
            for (i = 0; i < n; i++) {
                var j = (i + 1) % n
                var ex = contour[j][0] - contour[i][0]
                var ey = contour[j][1] - contour[i][1]
                var el = Math.sqrt(ex * ex + ey * ey)
                if (el < 1e-6) continue
                var normal = worldNormal(-ey / el, ex / el, 0)
                var shade = 0.42 + 0.38 * Math.max(0, normal[0] * light[0]
                                                       + normal[1] * light[1]
                                                       + normal[2] * light[2])
                var g = Math.round(shade * 255)
                ctx.beginPath()
                ctx.moveTo(top[i][0], top[i][1])
                ctx.lineTo(top[j][0], top[j][1])
                ctx.lineTo(bottom[j][0], bottom[j][1])
                ctx.lineTo(bottom[i][0], bottom[i][1])
                ctx.closePath()
                ctx.fillStyle = "rgb(" + g + "," + g + "," + g + ")"
                ctx.fill()
            }

            if (texture.status === Image.Ready) {
                var p0 = project(0, 0, half)
                var px = project(1, 0, half)
                var py = project(0, 1, half)
                var iw = 1616, ih = 973
                var is = 2.0 / Math.max(iw, ih)
                var vx = px[0] - p0[0], vy = px[1] - p0[1]
                var ux = py[0] - p0[0], uy = py[1] - p0[1]
                ctx.save()
                ctx.setTransform(
                    is * vx, is * vy,
                    -is * ux, -is * uy,
                    p0[0] - (iw / 2) * is * vx + (ih / 2) * is * ux,
                    p0[1] - (iw / 2) * is * vy + (ih / 2) * is * uy
                )
                ctx.drawImage(texture, 0, 0)
                ctx.restore()
            } else {
                ctx.beginPath()
                ctx.moveTo(top[0][0], top[0][1])
                for (i = 1; i < n; i++) ctx.lineTo(top[i][0], top[i][1])
                ctx.closePath()
                ctx.fillStyle = "#ffffff"
                ctx.fill()
            }
        }
    }
}
