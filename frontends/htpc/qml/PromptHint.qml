import QtQuick

import zeebx.htpc

// A button prompt: the button's icon (or several, for a combination) and what it does.
Item {
    id: hint

    property var buttons: ["south"]
    property string text: ""
    property real size: 28
    property color color: HtpcController.textColor
    property bool strong: false

    signal clicked()

    implicitWidth: row.implicitWidth
    implicitHeight: Math.max(size, label.implicitHeight)

    Row {
        id: row
        anchors.verticalCenter: parent.verticalCenter
        spacing: Math.round(hint.size * 0.32)

        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: Math.round(hint.size * 0.12)

            Repeater {
                model: hint.buttons

                ButtonGlyph {
                    anchors.verticalCenter: parent.verticalCenter
                    button: modelData
                    size: hint.size
                }
            }
        }

        Text {
            id: label
            anchors.verticalCenter: parent.verticalCenter
            visible: hint.text !== ""
            text: hint.text
            color: hint.color
            font.pixelSize: Math.round(hint.size * 0.6)
            font.weight: hint.strong ? Font.DemiBold : Font.Normal
        }
    }

    MouseArea {
        anchors.fill: parent
        onClicked: hint.clicked()
    }
}
