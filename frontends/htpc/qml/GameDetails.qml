import QtQuick
import QtQuick.Layouts

import zeebx
import zeebx.htpc

// 10-foot game details modal (opened with Action Y on a game in the library).
Rectangle {
    id: modal

    property var details: ({})
    property int line: -1
    required property var host
    // Open or closed. Not `visible`: the modal stays on screen while it closes, so the closing
    // can be seen.
    property bool shown: false

    color: "transparent"
    visible: shown || card.opacity > 0.01

    function dependsOn(versions, value) {
        return value
    }

    function tr(keyId) {
        return dependsOn([Language.version], Language.text(keyId))
    }

    function reset() {}

    function handleCommand(code) {
        if (code === 4 && line >= 0) {
            HtpcController.playSound("launch")
            host.closeDetails()
            host.launchGame(line)
        } else if (code === 6 && line >= 0) {
            host.toggleFavorite(line)
        } else if (code === 5 || code === 7) {
            host.closeDetails()
        }
    }

    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: modal.shown ? 0.8 : 0
        Behavior on opacity { NumberAnimation { duration: 200 } }

        MouseArea {
            anchors.fill: parent
            onClicked: host.closeDetails()
        }
    }

    Rectangle {
        id: card
        anchors.centerIn: parent
        // It pops out of the middle, overshooting a little, as the controller panel pops out of
        // its pill; closing is quicker and without the bounce.
        scale: modal.shown ? 1 : 0.8
        opacity: modal.shown ? 1 : 0
        Behavior on scale {
            NumberAnimation {
                duration: modal.shown ? 320 : 140
                easing.type: modal.shown ? Easing.OutBack : Easing.InCubic
                easing.overshoot: 1.6
            }
        }
        Behavior on opacity { NumberAnimation { duration: modal.shown ? 160 : 140 } }
        width: Math.min(parent.width - 80, 820)
        height: Math.min(parent.height - 80, 480)
        radius: 18
        color: HtpcController.surfaceSolidColor
        border.width: 2
        border.color: HtpcController.accentColor

        MouseArea { anchors.fill: parent }

        RowLayout {
            anchors.fill: parent
            anchors.margins: 28
            spacing: 24

            Rectangle {
                Layout.preferredWidth: 230
                Layout.fillHeight: true
                radius: 12
                color: HtpcController.bgColor
                clip: true
                border.width: 1
                border.color: HtpcController.borderColor

                Image {
                    anchors.fill: parent
                    source: details.cover !== undefined ? details.cover : ""
                    fillMode: Image.PreserveAspectCrop
                    smooth: !details.sharpCover
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 12

                Text {
                    text: (details.favorite ? "★  " : "") + (details.title !== undefined ? details.title : "")
                    color: HtpcController.textColor
                    font.pixelSize: 24
                    font.bold: true
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }

                Text {
                    text: details.description !== undefined ? details.description : ""
                    color: HtpcController.mutedColor
                    font.pixelSize: 15
                    wrapMode: Text.Wrap
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                }

                Rectangle {
                    Layout.fillWidth: true
                    height: 1
                    color: HtpcController.borderColor
                }

                ColumnLayout {
                    spacing: 4
                    Text {
                        visible: details.classId !== undefined && details.classId !== ""
                        text: "ClassID: " + details.classId + "   ·   " + (details.size || "")
                        color: HtpcController.mutedColor
                        font.pixelSize: 13
                        font.family: "monospace"
                    }
                    Text {
                        visible: details.path !== undefined && details.path !== ""
                        text: details.path || ""
                        color: HtpcController.mutedColor
                        font.pixelSize: 12
                        font.family: "monospace"
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                }

                RowLayout {
                    spacing: 14
                    Layout.topMargin: 6

                    Rectangle {
                        radius: 10
                        color: HtpcController.accentColor
                        Layout.preferredHeight: 52
                        Layout.preferredWidth: playLbl.implicitWidth + 36

                        PromptHint {
                            id: playLbl
                            anchors.centerIn: parent
                            buttons: ["south"]
                            text: modal.tr("htpc.prompt.play")
                            color: HtpcController.accentTextColor
                            strong: true
                            size: 28
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: {
                                host.closeDetails()
                                host.launchGame(modal.line)
                            }
                        }
                    }

                    Rectangle {
                        radius: 10
                        color: "transparent"
                        border.width: 1
                        border.color: HtpcController.accentColor
                        Layout.preferredHeight: 52
                        Layout.preferredWidth: favLbl.implicitWidth + 32

                        PromptHint {
                            id: favLbl
                            anchors.centerIn: parent
                            buttons: ["west"]
                            text: details.favorite ? modal.tr("htpc.prompt.unfavorite") : modal.tr("htpc.prompt.favorite")
                            size: 28
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: host.toggleFavorite(modal.line)
                        }
                    }

                    Rectangle {
                        radius: 10
                        color: "transparent"
                        border.width: 1
                        border.color: HtpcController.borderColor
                        Layout.preferredHeight: 52
                        Layout.preferredWidth: closeLbl.implicitWidth + 32

                        PromptHint {
                            id: closeLbl
                            anchors.centerIn: parent
                            buttons: ["east"]
                            text: modal.tr("htpc.prompt.back")
                            size: 28
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: host.closeDetails()
                        }
                    }
                }
            }
        }
    }
}
