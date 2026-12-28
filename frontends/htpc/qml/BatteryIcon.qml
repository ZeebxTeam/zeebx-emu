import QtQuick

import zeebx.htpc

// A controller's battery: an outline filled to the level, green above half, the palette's
// warning color to a fifth and its error color below, the accent with a bolt while charging. The
// percentage follows it when the player asked for it (`showPercent`). Nothing at all when the
// battery is unknown or the pad is wired: there is nothing to watch.
Row {
    id: battery

    // `""` unknown, `wired`, `discharging`, `charging`, `full` (as `HtpcController.batteryState`).
    property string state: ""
    // 0–100, -1 when there is none.
    property int level: -1
    property real size: 20
    property bool showPercent: false
    property color textColor: HtpcController.mutedColor

    readonly property bool known: state === "discharging" || state === "charging" || state === "full"
    readonly property bool charging: state === "charging"
    readonly property int shown: state === "full" ? 100 : Math.max(0, Math.min(100, level))
    readonly property color fill: charging ? HtpcController.accentColor
        : shown > 50 ? "#3ec46d"
        : shown > 20 ? HtpcController.warningColor
        : HtpcController.errorColor

    visible: known
    spacing: size * 0.35
    // A pulse stopped halfway would leave the level dimmed.
    onChargingChanged: if (!charging) levelFill.opacity = 1

    Item {
        anchors.verticalCenter: parent.verticalCenter
        width: battery.size * 1.9
        height: battery.size

        Rectangle {
            id: body
            width: parent.width - battery.size * 0.18
            height: parent.height
            radius: battery.size * 0.24
            color: "transparent"
            border.width: Math.max(1.5, battery.size * 0.1)
            border.color: Qt.rgba(1, 1, 1, 0.75)

            Rectangle {
                id: levelFill
                x: body.border.width + battery.size * 0.08
                y: x
                height: body.height - 2 * x
                width: Math.max(height * 0.35, (body.width - 2 * x) * battery.shown / 100)
                radius: battery.size * 0.12
                color: battery.fill

                // Charging: a slow pulse, so it reads as "in progress" from across the room.
                SequentialAnimation on opacity {
                    running: battery.charging && battery.visible
                    loops: Animation.Infinite
                    NumberAnimation { to: 0.55; duration: 900; easing.type: Easing.InOutSine }
                    NumberAnimation { to: 1.0; duration: 900; easing.type: Easing.InOutSine }
                }
            }

            // The bolt, drawn: the typeface has no glyph for it.
            Canvas {
                anchors.centerIn: parent
                width: parent.height * 0.9
                height: parent.height * 0.9
                visible: battery.charging
                onPaint: {
                    const ctx = getContext("2d")
                    ctx.reset()
                    const w = width, h = height
                    ctx.fillStyle = "#ffffff"
                    ctx.strokeStyle = "rgba(0,0,0,0.55)"
                    ctx.lineWidth = Math.max(1, w * 0.06)
                    ctx.beginPath()
                    ctx.moveTo(w * 0.58, 0)
                    ctx.lineTo(w * 0.18, h * 0.56)
                    ctx.lineTo(w * 0.46, h * 0.56)
                    ctx.lineTo(w * 0.38, h)
                    ctx.lineTo(w * 0.82, h * 0.40)
                    ctx.lineTo(w * 0.53, h * 0.40)
                    ctx.closePath()
                    ctx.stroke()
                    ctx.fill()
                }
                onWidthChanged: requestPaint()
                onVisibleChanged: requestPaint()
            }
        }

        // The terminal.
        Rectangle {
            anchors.left: body.right
            anchors.leftMargin: battery.size * 0.04
            anchors.verticalCenter: parent.verticalCenter
            width: battery.size * 0.14
            height: battery.size * 0.42
            radius: width / 2
            color: Qt.rgba(1, 1, 1, 0.75)
        }
    }

    Text {
        visible: battery.showPercent
        anchors.verticalCenter: parent.verticalCenter
        text: battery.shown + "%"
        color: battery.textColor
        font.pixelSize: battery.size * 0.8
        font.weight: Font.DemiBold
    }
}
