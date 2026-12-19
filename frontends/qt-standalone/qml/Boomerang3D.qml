import QtQuick

// The Boomerang texture in a 2D projection of a 3D orientation.
// The reference is the normal grip (gravity down the controller's Y axis), so that
// grip shows the face upright and flat; pitching or rolling the controller
// foreshortens the texture like a real card.
Item {
    id: root

    property real ax: 0
    property real ay: 1
    property real az: 0
    property string texture: "qrc:/zeebx/boomerang.png"

    readonly property real magnitude: Math.sqrt(ax * ax + ay * ay + az * az)
    readonly property real gx: magnitude > 0.0001 ? ax / magnitude : 0
    readonly property real gy: magnitude > 0.0001 ? ay / magnitude : 1
    readonly property real gz: magnitude > 0.0001 ? az / magnitude : 0

    // Shortest rotation taking the measured gravity vector to the reference [0, 1, 0].
    readonly property real dot: gy
    readonly property real crossLength: Math.sqrt(gz * gz + gx * gx)
    // The clamp keeps the card visible near edge-on; the numeric line and the 2D
    // steering view carry the full value.
    readonly property real tiltAngle: Math.min(80, Math.acos(Math.max(-1, Math.min(1, dot))) * 180 / Math.PI)
    readonly property real axisX: crossLength > 0.0001 ? -gz / crossLength : (gy < 0 ? 1 : 0)
    readonly property real axisY: 0
    readonly property real axisZ: crossLength > 0.0001 ? gx / crossLength : 0

    Image {
        id: face

        anchors.centerIn: parent
        width: Math.min(root.width, root.height * 1.4)
        source: root.texture
        fillMode: Image.PreserveAspectFit
        smooth: true
        transform: Rotation {
            origin.x: face.width / 2
            origin.y: face.height / 2
            axis.x: root.axisX
            axis.y: root.axisY
            axis.z: root.axisZ
            angle: root.tiltAngle
        }
    }
}
