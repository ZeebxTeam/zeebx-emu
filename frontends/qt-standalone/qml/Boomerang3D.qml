import QtQuick

// The Boomerang texture in a true 3D perspective, rendered by the Rust image provider.
// `ax`, `ay` and `az` are the accelerometer in g; the source changes as they move.
Item {
    id: root

    property real ax: 0
    property real ay: 1
    property real az: 0

    Image {
        anchors.fill: parent
        source: "image://zeebx/boomerang3d/" + root.ax.toFixed(2) + "/" + root.ay.toFixed(2) + "/"
                + root.az.toFixed(2)
        cache: false
        asynchronous: false
        fillMode: Image.PreserveAspectFit
        smooth: true
        mipmap: true
    }
}
