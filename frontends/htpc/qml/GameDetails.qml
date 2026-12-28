import QtQuick

import zeebx
import zeebx.htpc

// The game's details (Y on a game in the library): its case, its name, rating, size and
// description, and what can be done with it — play, mark it as a favorite, go back. It pops out
// of the middle of the screen as the controller panel pops out of its pill.
Item {
    id: modal

    property var details: ({})
    property int line: -1
    required property var host
    // Open or closed. Not `visible`: the modal stays on screen while it closes, so the closing
    // can be seen.
    property bool shown: false

    visible: shown || card.opacity > 0.01

    // Every size is in 1080p pixels times `u`, like the theme's.
    readonly property real u: Math.max(0.5, height / 1080)
    readonly property bool favorite: !!details.favorite

    function dependsOn(versions, value) {
        return value
    }

    function tr(keyId) {
        return dependsOn([Language.version], Language.text(keyId))
    }

    function text(value) {
        return value !== undefined && value !== null ? String(value) : ""
    }

    function reset() {}

    function play() {
        if (line < 0)
            return
        HtpcController.playSound("launch")
        host.closeDetails()
        host.launchGame(line)
    }

    function handleCommand(code) {
        if (code === 4) {
            play()
        } else if (code === 6 && line >= 0) {
            host.toggleFavorite(line)
        } else if (code === 5 || code === 7) {
            host.closeDetails()
        }
    }

    // The rest of the screen, dimmed; a click there closes.
    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: modal.shown ? 0.78 : 0
        Behavior on opacity { NumberAnimation { duration: 200 } }

        MouseArea {
            anchors.fill: parent
            onClicked: host.closeDetails()
        }
    }

    Rectangle {
        id: card
        anchors.centerIn: parent
        width: Math.min(parent.width - 160 * modal.u, 1500 * modal.u)
        height: Math.min(parent.height - 140 * modal.u, 760 * modal.u)
        radius: 30 * modal.u
        color: HtpcController.surfaceSolidColor
        border.width: 1
        border.color: HtpcController.borderColor
        clip: true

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

        MouseArea { anchors.fill: parent }

        // The cover again, large and faint behind everything: the card takes the game's colors.
        Image {
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: parent.width * 0.7
            source: modal.text(modal.details.cover)
            fillMode: Image.PreserveAspectCrop
            opacity: 0.16
            smooth: true
        }
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.30; color: HtpcController.surfaceSolidColor }
                GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0) }
            }
        }

        // The case.
        Item {
            id: caseBox
            x: 56 * modal.u
            anchors.verticalCenter: parent.verticalCenter
            height: card.height - 112 * modal.u
            width: coverImage.sourceSize.height > 0
                ? Math.min(height * coverImage.sourceSize.width / coverImage.sourceSize.height, card.width * 0.36)
                : height * 0.75

            Rectangle {
                x: -8 * modal.u
                y: 18 * modal.u
                width: parent.width + 16 * modal.u
                height: parent.height
                radius: 18 * modal.u
                color: "#66000000"
            }

            Rectangle {
                anchors.fill: parent
                radius: 14 * modal.u
                color: HtpcController.bgColor
                clip: true

                Image {
                    id: coverImage
                    anchors.fill: parent
                    source: modal.text(modal.details.cover)
                    fillMode: Image.PreserveAspectCrop
                    smooth: !modal.details.sharpCover
                    mipmap: !modal.details.sharpCover
                }
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.22) }
                        GradientStop { position: 0.38; color: Qt.rgba(1, 1, 1, 0.03) }
                        GradientStop { position: 0.39; color: Qt.rgba(1, 1, 1, 0.0) }
                        GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.16) }
                    }
                }
                Rectangle {
                    width: 6 * modal.u
                    height: parent.height
                    color: Qt.rgba(1, 1, 1, 0.16)
                }
            }

            // A favorite's star, on the case's corner, as on the stage.
            Rectangle {
                anchors.top: parent.top
                anchors.right: parent.right
                anchors.margins: -16 * modal.u
                width: 60 * modal.u
                height: width
                radius: width / 2
                color: HtpcController.accentColor
                border.width: 4 * modal.u
                border.color: HtpcController.surfaceSolidColor
                scale: modal.favorite ? 1 : 0
                Behavior on scale { NumberAnimation { duration: 260; easing.type: Easing.OutBack; easing.overshoot: 2.2 } }

                Text {
                    anchors.centerIn: parent
                    text: "★"
                    color: HtpcController.accentTextColor
                    font.pixelSize: 34 * modal.u
                }
            }
        }

        // What the game is, and what to do with it.
        Item {
            anchors.left: caseBox.right
            anchors.leftMargin: 64 * modal.u
            anchors.right: parent.right
            anchors.rightMargin: 64 * modal.u
            anchors.top: caseBox.top
            anchors.bottom: caseBox.bottom

            Text {
                id: title
                width: parent.width
                text: modal.text(modal.details.title)
                color: HtpcController.textColor
                font.pixelSize: 54 * modal.u
                font.weight: Font.Bold
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
                lineHeight: 0.95
            }

            Flow {
                id: chips
                anchors.top: title.bottom
                anchors.topMargin: 22 * modal.u
                width: parent.width
                spacing: 14 * modal.u

                Image {
                    visible: modal.text(modal.details.rating) !== ""
                    source: modal.text(modal.details.rating)
                    height: 50 * modal.u
                    width: sourceSize.height > 0 ? height * sourceSize.width / sourceSize.height : height
                    fillMode: Image.PreserveAspectFit
                    smooth: true
                    mipmap: true
                }

                Repeater {
                    model: [
                        { show: modal.favorite, text: "★  " + modal.tr("htpc.tab.favorites"), accent: true },
                        { show: modal.text(modal.details.size) !== "", text: modal.text(modal.details.size), accent: false },
                        { show: modal.text(modal.details.classId) !== "", text: "ClassID  " + modal.text(modal.details.classId), accent: false },
                    ]

                    Rectangle {
                        visible: modelData.show
                        height: 50 * modal.u
                        width: chipText.implicitWidth + 36 * modal.u
                        radius: height / 2
                        color: modelData.accent ? HtpcController.accentColor : Qt.rgba(1, 1, 1, 0.08)
                        border.width: modelData.accent ? 0 : 1
                        border.color: Qt.rgba(1, 1, 1, 0.10)

                        Text {
                            id: chipText
                            anchors.centerIn: parent
                            text: modelData.text
                            color: modelData.accent ? HtpcController.accentTextColor : HtpcController.textColor
                            font.pixelSize: 19 * modal.u
                            font.weight: Font.DemiBold
                        }
                    }
                }
            }

            Text {
                anchors.top: chips.bottom
                anchors.topMargin: 28 * modal.u
                anchors.bottom: path.top
                anchors.bottomMargin: 20 * modal.u
                width: parent.width
                text: modal.text(modal.details.description)
                color: HtpcController.mutedColor
                font.pixelSize: 23 * modal.u
                lineHeight: 1.18
                wrapMode: Text.Wrap
                elide: Text.ElideRight
            }

            Text {
                id: path
                anchors.bottom: actions.top
                anchors.bottomMargin: 26 * modal.u
                width: parent.width
                text: modal.text(modal.details.path)
                color: HtpcController.mutedColor
                opacity: 0.7
                font.pixelSize: 15 * modal.u
                elide: Text.ElideMiddle
            }

            Row {
                id: actions
                anchors.bottom: parent.bottom
                spacing: 18 * modal.u

                Repeater {
                    model: [
                        { id: "play", button: "south", text: modal.tr("htpc.prompt.play"), filled: true },
                        { id: "favorite", button: "west", text: modal.favorite ? modal.tr("htpc.prompt.unfavorite") : modal.tr("htpc.prompt.favorite"), filled: false },
                        { id: "back", button: "east", text: modal.tr("htpc.prompt.back"), filled: false },
                    ]

                    Rectangle {
                        height: 72 * modal.u
                        width: actionHint.implicitWidth + 64 * modal.u
                        radius: height / 2
                        color: modelData.filled ? HtpcController.accentColor : Qt.rgba(1, 1, 1, 0.06)
                        border.width: modelData.filled ? 0 : 2 * modal.u
                        border.color: modelData.id === "favorite" ? HtpcController.accentColor : Qt.rgba(1, 1, 1, 0.14)

                        PromptHint {
                            id: actionHint
                            anchors.centerIn: parent
                            buttons: [modelData.button]
                            text: modelData.text
                            color: modelData.filled ? HtpcController.accentTextColor : HtpcController.textColor
                            strong: modelData.filled
                            size: 40 * modal.u
                        }

                        MouseArea {
                            anchors.fill: parent
                            onClicked: {
                                if (modelData.id === "play")
                                    modal.play()
                                else if (modelData.id === "favorite")
                                    modal.host.toggleFavorite(modal.line)
                                else
                                    modal.host.closeDetails()
                            }
                        }
                    }
                }
            }
        }
    }
}
