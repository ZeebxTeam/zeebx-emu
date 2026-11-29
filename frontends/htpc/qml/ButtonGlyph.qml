import QtQuick
import QtQuick.Window

import zeebx.htpc

// A controller button's icon, as the pad in the player's hands prints it: an Xbox A, a
// PlayStation ✕, a Nintendo B — `HtpcController.glyphFamily` follows the last pad used.
//
// `button` is a position (`south`, `east`, `west`, `north`, `left_shoulder`, `right_shoulder`,
// `left_trigger`, `right_trigger`, `start`, `select`, `guide`, `dpad`, `dpad_up`…,
// `left_stick`, `left_stick_click`…). The icon is drawn from vectors at the size it is shown,
// so it stays sharp at any TV resolution.
Image {
    id: glyph

    property string button: "south"
    // Another pad's buttons, for a list of pads; empty for the one in the player's hands.
    property string family: ""
    property real size: 28

    readonly property int pixels: Math.max(8, Math.ceil(size * Screen.devicePixelRatio))

    height: size
    width: sourceSize.height > 0 ? size * sourceSize.width / sourceSize.height : size
    source: "image://zeebx/glyph/" + (family !== "" ? family : HtpcController.glyphFamily) + "/" + button + "/" + pixels
    fillMode: Image.PreserveAspectFit
    smooth: true
}
