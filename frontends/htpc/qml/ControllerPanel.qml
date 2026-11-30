import QtQuick

import zeebx
import zeebx.htpc

// The controller panel: Start on player 1's controller opens it, under the controller pill in
// the top right. What the pad is, how the console sees it, and the other connected pads to hand
// player 1 to — the way out when the chosen pad is gone.
Item {
    id: panel

    required property var host

    property int rowIndex: 0
    property int revision: 0
    // Open or closed. Not `visible`: the panel stays on screen while it closes, so the closing
    // can be seen.
    property bool shown: false

    visible: shown || card.opacity > 0.01

    readonly property real u: Math.max(0.5, height / 1080)

    function dependsOn(versions, value) {
        return value
    }

    function tr(keyId) {
        return dependsOn([Language.version], Language.text(keyId))
    }

    function onOff(value) {
        return value ? tr("controls.port.on") : tr("common.off")
    }

    function reset() {
        rowIndex = 0
        revision += 1
    }

    function rows() {
        const prompts = HtpcController.promptLabels()
        const combos = HtpcController.quickComboLabels()
        const list = [
            { id: "kind", label: tr("controls.kind"), value: HtpcController.port0DeviceLabel() },
            { id: "dpad", label: tr("controls.dpad_to_analog"), value: onOff(HtpcController.port0DpadToAxes()) },
            {
                id: "prompts",
                label: tr("htpc.settings.prompts"),
                value: prompts[HtpcController.currentPromptIndex()] || "",
                count: prompts.length,
                index: HtpcController.currentPromptIndex(),
            },
            {
                id: "quick",
                label: tr("htpc.settings.quick_combo"),
                value: combos[HtpcController.currentQuickComboIndex()] || "",
                count: combos.length,
                index: HtpcController.currentQuickComboIndex(),
            },
        ]
        // The other connected pads: choosing one makes it player 1's.
        const names = HtpcController.padNames()
        const kinds = HtpcController.padKinds()
        const families = HtpcController.padGlyphFamilies()
        const batteries = HtpcController.padBatteries()
        const current = HtpcController.playerPad(0)
        const mine = current === -2 ? 0 : current
        for (let i = 0; i < names.length; i++) {
            if (i === mine)
                continue
            const battery = (batteries[i] || ":-1").split(":")
            list.push({ id: "pad", index: i, label: names[i], value: kinds[i], family: families[i],
                        batteryState: battery[0], batteryLevel: parseInt(battery[1]), header: list.length === 4 })
        }
        list.push({ id: "settings", label: tr("htpc.pad.settings"), value: "" })
        return list
    }

    function apply(step) {
        const all = rows()
        const row = all[rowIndex]
        if (!row)
            return
        if (row.id === "kind") {
            HtpcController.togglePort0Device()
        } else if (row.id === "dpad") {
            HtpcController.togglePort0DpadToAxes()
        } else if (row.id === "prompts") {
            HtpcController.selectPrompt((row.index + step + row.count) % row.count)
        } else if (row.id === "quick") {
            HtpcController.selectQuickCombo((row.index + step + row.count) % row.count)
        } else if (row.id === "pad") {
            HtpcController.setPlayerPad(0, row.index)
            HtpcController.playSound("confirm")
            host.showToast(tr("htpc.pad.primary_set").replace("{name}", row.label), false)
            rowIndex = 0
            revision += 1
            return
        } else if (row.id === "settings") {
            host.closeControllerPanel()
            host.openSettings(4)
            return
        }
        HtpcController.playSound("toggle")
        revision += 1
    }

    function handleCommand(code) {
        const count = rows().length
        if (code === 0) {
            rowIndex = (rowIndex - 1 + count) % count
            HtpcController.playSound("navigate")
        } else if (code === 1) {
            rowIndex = (rowIndex + 1) % count
            HtpcController.playSound("navigate")
        } else if (code === 2) {
            apply(-1)
        } else if (code === 3 || code === 4) {
            apply(1)
        } else if (code === 5 || code === 10) {
            host.closeControllerPanel()
        }
    }

    // Anywhere outside the card closes it; the rest of the screen dims a little while it is open.
    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: panel.shown ? 0.35 : 0
        Behavior on opacity { NumberAnimation { duration: 200 } }

        MouseArea {
            anchors.fill: parent
            onClicked: panel.host.closeControllerPanel()
        }
    }

    Rectangle {
        id: card
        anchors.right: parent.right
        anchors.rightMargin: 56 * panel.u
        y: 104 * panel.u
        width: 600 * panel.u
        height: column.implicitHeight + 48 * panel.u
        radius: 22 * panel.u
        color: HtpcController.surfaceSolidColor
        border.width: 1
        border.color: HtpcController.borderColor

        // It grows out of the controller pill — from its top right corner, overshooting a
        // little, as a bubble pops — and shrinks back into it, quicker and without the bounce.
        transformOrigin: Item.TopRight
        scale: panel.shown ? 1 : 0.78
        opacity: panel.shown ? 1 : 0
        Behavior on scale {
            NumberAnimation {
                duration: panel.shown ? 320 : 140
                easing.type: panel.shown ? Easing.OutBack : Easing.InCubic
                easing.overshoot: 1.7
            }
        }
        Behavior on opacity { NumberAnimation { duration: panel.shown ? 160 : 140 } }

        // The card's pointer, up to the pill.
        Rectangle {
            width: 22 * panel.u
            height: width
            rotation: 45
            x: parent.width - 120 * panel.u
            y: -width / 2
            color: parent.color
            border.width: 1
            border.color: HtpcController.borderColor
            z: -1
        }

        MouseArea { anchors.fill: parent }

        Column {
            id: column
            x: 28 * panel.u
            y: 24 * panel.u
            width: parent.width - 56 * panel.u
            spacing: 10 * panel.u

            // Who player 1 is.
            Row {
                spacing: 18 * panel.u

                Rectangle {
                    width: 72 * panel.u
                    height: width
                    radius: width / 2
                    color: HtpcController.accentSoftColor

                    ButtonGlyph {
                        anchors.centerIn: parent
                        button: "guide"
                        size: 48 * panel.u
                    }
                }

                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4 * panel.u

                    Text {
                        text: HtpcController.controllerName !== "" ? HtpcController.controllerName : HtpcController.controllerStatus
                        color: HtpcController.textColor
                        font.pixelSize: 24 * panel.u
                        font.weight: Font.Bold
                        width: column.width - 90 * panel.u
                        elide: Text.ElideRight
                    }
                    Row {
                        spacing: 14 * panel.u

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: panel.dependsOn([panel.revision, HtpcController.themeVersion], HtpcController.primaryPadInfo())
                                + "   ·   " + HtpcController.controllerStatus
                            color: HtpcController.mutedColor
                            font.pixelSize: 15 * panel.u
                        }
                        // In the panel the percentage always shows: it is where to look closer.
                        BatteryIcon {
                            anchors.verticalCenter: parent.verticalCenter
                            state: HtpcController.batteryState
                            level: HtpcController.batteryLevel
                            showPercent: true
                            size: 16 * panel.u
                        }
                    }
                }
            }

            Item { width: 1; height: 6 * panel.u }

            Repeater {
                model: panel.dependsOn([panel.revision, HtpcController.themeVersion, Language.version], panel.rows())

                Column {
                    width: column.width
                    spacing: 6 * panel.u
                    // The rows arrive one after the other, a beat apart, behind the card.
                    opacity: panel.shown ? 1 : 0
                    transform: Translate { x: panel.shown ? 0 : 18 * panel.u; Behavior on x { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } } }
                    Behavior on opacity {
                        SequentialAnimation {
                            PauseAnimation { duration: panel.shown ? 60 + index * 35 : 0 }
                            NumberAnimation { duration: 200 }
                        }
                    }

                    Text {
                        visible: !!modelData.header
                        topPadding: 10 * panel.u
                        text: panel.tr("htpc.pad.switch")
                        color: HtpcController.accentColor
                        font.pixelSize: 14 * panel.u
                        font.weight: Font.Bold
                        font.letterSpacing: 2 * panel.u
                        font.capitalization: Font.AllUppercase
                    }

                    Rectangle {
                        readonly property bool focused: index === panel.rowIndex
                        width: column.width
                        height: 58 * panel.u
                        radius: 12 * panel.u
                        color: focused ? HtpcController.accentSoftColor : "transparent"
                        border.width: focused ? 2 : 0
                        border.color: HtpcController.accentColor

                        Row {
                            anchors.left: parent.left
                            anchors.leftMargin: 18 * panel.u
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 14 * panel.u

                            ButtonGlyph {
                                visible: modelData.id === "pad"
                                anchors.verticalCenter: parent.verticalCenter
                                family: modelData.family || ""
                                button: "south"
                                size: 30 * panel.u
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: modelData.label
                                color: HtpcController.textColor
                                font.pixelSize: 19 * panel.u
                                font.weight: parent.parent.focused ? Font.DemiBold : Font.Normal
                                width: Math.min(implicitWidth, column.width * 0.55)
                                elide: Text.ElideRight
                            }
                        }

                        BatteryIcon {
                            visible: modelData.id === "pad" && known
                            anchors.right: rowValue.left
                            anchors.rightMargin: 16 * panel.u
                            anchors.verticalCenter: parent.verticalCenter
                            state: modelData.batteryState || ""
                            level: modelData.batteryLevel !== undefined ? modelData.batteryLevel : -1
                            showPercent: HtpcController.batteryPercentShown
                            size: 15 * panel.u
                        }

                        Text {
                            id: rowValue
                            anchors.right: parent.right
                            anchors.rightMargin: 18 * panel.u
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.id === "settings" ? "›"
                                : (modelData.count !== undefined && parent.focused ? "‹  " + modelData.value + "  ›" : modelData.value)
                            color: parent.focused ? HtpcController.textColor : HtpcController.mutedColor
                            font.pixelSize: (modelData.id === "settings" ? 26 : 17) * panel.u
                            font.weight: Font.DemiBold
                        }

                        MouseArea {
                            anchors.fill: parent
                            onClicked: {
                                panel.rowIndex = index
                                panel.apply(1)
                            }
                        }
                    }
                }
            }

            Item { width: 1; height: 4 * panel.u }

            Row {
                spacing: 28 * panel.u

                PromptHint {
                    buttons: ["south"]
                    text: panel.tr("htpc.prompt.change")
                    size: 28 * panel.u
                }
                PromptHint {
                    buttons: ["east"]
                    text: panel.tr("htpc.prompt.back")
                    size: 28 * panel.u
                    onClicked: panel.host.closeControllerPanel()
                }
            }

            Text {
                width: parent.width
                text: panel.tr("htpc.pad.claim_hint")
                color: HtpcController.mutedColor
                font.pixelSize: 14 * panel.u
                wrapMode: Text.Wrap
            }
        }
    }
}
