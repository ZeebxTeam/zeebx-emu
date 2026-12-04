import QtQuick

import zeebx
import zeebx.htpc

// 100% gamepad-driven HTPC settings screen: categories as tabs across the top, options below.
// Shares settings.json with zeebx-qt and adds HTPC theme selection, per-theme palette & accent
// colors, button prompts, Quick Menu combo, TV overscan and in-app ROMs folder picker.
Rectangle {
    id: settingsView

    required property var coreSettings
    required property var library
    required property var host

    property int categoryIndex: 0
    property int rowIndex: 0
    property int revision: 0

    // The new-version check and the installation, shared with `zeebx-qt`: the same core answers
    // both, and each frontend installs from its own manifest (`latest-htpc.json` here).
    Notices {
        id: notices
    }

    // What the Updates tab shows changes on its own — the answer arrives, the download advances —
    // so it is read again while the tab is open. Only a change rebuilds the rows: rebuilding them
    // every beat would restart their animations.
    property string updateSignature: ""
    Timer {
        interval: 250
        repeat: true
        running: settingsView.visible && settingsView.categoryIndex === settingsView.updatesCategory
        onTriggered: {
            const signature = [coreSettings.updateStatus(), notices.updateStep(),
                               notices.updateText(), Math.round(notices.updateFraction() * 100)].join("|")
            if (signature === settingsView.updateSignature)
                return
            settingsView.updateSignature = signature
            settingsView.revision += 1
            const count = settingsView.updateRows().length
            if (settingsView.rowIndex >= count)
                settingsView.rowIndex = count - 1
        }
    }


    function dependsOn(versions, value) {
        return value
    }

    function tr(keyId) {
        return dependsOn([Language.version], Language.text(keyId))
    }

    function reset() {
        categoryIndex = 0
        rowIndex = 0
        revision += 1
    }

    function categories() {
        return [
            { id: "appearance", label: tr("htpc.settings.cat.appearance") },
            { id: "library", label: tr("htpc.settings.cat.library") },
            { id: "video", label: tr("htpc.settings.cat.video") },
            { id: "audio", label: tr("htpc.settings.cat.audio") },
            { id: "controls", label: tr("htpc.settings.cat.controls") },
            { id: "updates", label: tr("settings.updates") },
            { id: "system", label: tr("htpc.settings.cat.system") },
        ]
    }

    function safeLabel(list, idx) {
        if (!list || list.length === 0)
            return "—"
        const i = Math.max(0, Math.min(list.length - 1, idx))
        return list[i]
    }

    // A player's controller, chosen among the connected ones. The first choice is "the first
    // connected" for player 1 and "none" for player 2; a chosen pad that is not connected shows
    // as such, so the user sees why the game gets nothing.
    function padRow(port) {
        const names = HtpcController.padNames()
        const current = HtpcController.playerPad(port)
        const first = port === 0 ? tr("htpc.settings.pad_auto") : tr("htpc.settings.pad_none")
        let value = first
        if (current === -3)
            value = tr("htpc.settings.pad_auto_second")
        else if (current === -1)
            value = tr("htpc.pad.disconnected")
        else if (current >= 0)
            value = names[current]
        return {
            id: "htpc.pad",
            port: port,
            label: tr(port === 0 ? "htpc.settings.p1_pad" : "htpc.settings.p2_pad"),
            value: value,
            kind: "cycle",
            count: names.length + 1,
            index: current < 0 ? 0 : current + 1,
        }
    }

    function rowsForCategory(catIdx) {
        if (catIdx === 0) {
            // Appearance & HTPC Themes (with per-theme color palette and accent!)
            const tNames = HtpcController.themeNames()
            const pLabels = HtpcController.paletteLabels()
            const aLabels = HtpcController.accentLabels()
            return [
                {
                    id: "htpc.theme",
                    label: tr("htpc.settings.theme"),
                    value: safeLabel(tNames, HtpcController.currentThemeIndex()),
                    kind: "cycle",
                    count: tNames.length,
                    index: HtpcController.currentThemeIndex(),
                },
                {
                    id: "htpc.palette",
                    label: tr("htpc.settings.palette"),
                    value: safeLabel(pLabels, HtpcController.currentPaletteIndex()),
                    kind: "cycle",
                    count: pLabels.length,
                    index: HtpcController.currentPaletteIndex(),
                },
                {
                    id: "htpc.accent",
                    label: tr("htpc.settings.accent"),
                    value: safeLabel(aLabels, HtpcController.currentAccentIndex()),
                    kind: "cycle",
                    count: aLabels.length,
                    index: HtpcController.currentAccentIndex(),
                },
                {
                    id: "htpc.overscan",
                    label: tr("htpc.settings.overscan"),
                    value: HtpcController.overscanPercent + "%",
                    kind: "cycle",
                    count: 9,
                    index: HtpcController.overscanPercent,
                },
                {
                    id: "htpc.reload_themes",
                    label: tr("htpc.settings.theme_reload"),
                    value: HtpcController.themesDir(),
                    kind: "action",
                },
            ]
        }
        if (catIdx === 1) {
            // Library & Folders
            const roms = HtpcController.romsDir()
            return [
                {
                    id: "library.roms_dir",
                    label: tr("htpc.settings.roms_dir"),
                    value: roms !== "" ? roms : "—",
                    kind: "action",
                },
                {
                    id: "library.rescan",
                    label: tr("htpc.settings.rescan_library"),
                    value: library ? library.count : "",
                    kind: "action",
                },
                {
                    id: "game_names_from_file",
                    label: tr("settings.game_names_from_file"),
                    value: coreSettings.value("game_names_from_file") ? tr("controls.port.on") : tr("common.off"),
                    kind: "core_bool",
                },
            ]
        }
        if (catIdx === 2) {
            // Video & TV
            const scaleOpts = coreSettings.options("graphics.scaling")
            const resOpts = coreSettings.options("graphics.resolucao_interna")
            const aspectOpts = coreSettings.options("graphics.proporcao")
            return [
                {
                    id: "graphics.gpu_rasterizer",
                    label: tr("graphics.gpu_rasterizer"),
                    value: coreSettings.value("graphics.gpu_rasterizer") ? tr("controls.port.on") : tr("common.off"),
                    kind: "core_bool",
                },
                {
                    id: "graphics.resolucao_interna",
                    label: tr("graphics.internal_resolution"),
                    value: safeLabel(resOpts, coreSettings.value("graphics.resolucao_interna")),
                    kind: "core_cycle",
                    count: resOpts.length,
                    index: coreSettings.value("graphics.resolucao_interna"),
                },
                {
                    id: "graphics.scaling",
                    label: tr("graphics.scaling"),
                    value: safeLabel(scaleOpts, coreSettings.value("graphics.scaling")),
                    kind: "core_cycle",
                    count: scaleOpts.length,
                    index: coreSettings.value("graphics.scaling"),
                },
                {
                    id: "graphics.proporcao",
                    label: tr("graphics.aspect"),
                    value: safeLabel(aspectOpts, coreSettings.value("graphics.proporcao")),
                    kind: "core_cycle",
                    count: aspectOpts.length,
                    index: coreSettings.value("graphics.proporcao"),
                },
                {
                    id: "graphics.smooth",
                    label: tr("graphics.smooth"),
                    value: coreSettings.value("graphics.smooth") ? tr("controls.port.on") : tr("common.off"),
                    kind: "core_bool",
                },
                {
                    id: "graphics.neblina",
                    label: tr("graphics.fog"),
                    value: coreSettings.value("graphics.neblina") ? tr("controls.port.on") : tr("common.off"),
                    kind: "core_bool",
                },
                {
                    id: "debug.metricas",
                    label: tr("debug.metricas"),
                    value: coreSettings.value("debug.metricas") ? tr("controls.port.on") : tr("common.off"),
                    kind: "core_bool",
                },
            ]
        }
        if (catIdx === 3) {
            // Audio
            const vol = Math.round(coreSettings.value("audio.volume"))
            return [
                {
                    id: "audio.enabled",
                    label: tr("audio.enabled"),
                    value: coreSettings.value("audio.enabled") ? tr("controls.port.on") : tr("common.off"),
                    kind: "core_bool",
                },
                {
                    id: "audio.volume",
                    label: tr("audio.volume"),
                    value: vol + "%",
                    kind: "volume",
                    index: vol,
                },
                {
                    id: "audio.midi_effects",
                    label: tr("audio.midi_effects"),
                    value: coreSettings.value("audio.midi_effects") ? tr("controls.port.on") : tr("common.off"),
                    kind: "core_bool",
                },
                {
                    id: "htpc.ui_sounds",
                    label: tr("htpc.settings.ui_sounds"),
                    value: HtpcController.uiSoundsOn() ? tr("controls.port.on") : tr("common.off"),
                    kind: "action",
                },
                {
                    id: "htpc.ui_sound_volume",
                    label: tr("htpc.settings.ui_sound_volume"),
                    value: HtpcController.uiSoundVolume() + "%",
                    kind: "volume",
                    index: HtpcController.uiSoundVolume(),
                },
                {
                    id: "htpc.music",
                    label: tr("htpc.settings.music"),
                    value: HtpcController.musicOn() ? tr("controls.port.on") : tr("common.off"),
                    kind: "action",
                },
                {
                    id: "htpc.music_volume",
                    label: tr("htpc.settings.music_volume"),
                    value: HtpcController.musicVolume() + "%",
                    kind: "volume",
                    index: HtpcController.musicVolume(),
                },
            ]
        }
        if (catIdx === 4) {
            // Controllers: who plays, how the console sees it, and how the prompts look.
            const qLabels = HtpcController.quickComboLabels()
            const prLabels = HtpcController.promptLabels()
            return [
                padRow(0),
                padRow(1),
                {
                    id: "htpc.battery_percent",
                    label: tr("htpc.settings.battery_percent"),
                    value: HtpcController.batteryPercentShown ? tr("controls.port.on") : tr("common.off"),
                    kind: "action",
                },
                {
                    id: "htpc.controller_light",
                    label: tr("htpc.settings.controller_light"),
                    value: HtpcController.controllerLight() ? tr("controls.port.on") : tr("common.off"),
                    kind: "action",
                },
                {
                    id: "htpc.prompts",
                    label: tr("htpc.settings.prompts"),
                    value: safeLabel(prLabels, HtpcController.currentPromptIndex()),
                    kind: "cycle",
                    count: prLabels.length,
                    index: HtpcController.currentPromptIndex(),
                },
                {
                    id: "htpc.quick_combo",
                    label: tr("htpc.settings.quick_combo"),
                    value: safeLabel(qLabels, HtpcController.currentQuickComboIndex()),
                    kind: "cycle",
                    count: qLabels.length,
                    index: HtpcController.currentQuickComboIndex(),
                },
                {
                    id: "htpc.port0_device",
                    label: tr("controls.kind"),
                    value: HtpcController.port0DeviceLabel(),
                    kind: "action",
                },
                {
                    id: "htpc.dpad_to_axes",
                    label: tr("controls.dpad_to_analog"),
                    value: HtpcController.port0DpadToAxes() ? tr("controls.port.on") : tr("common.off"),
                    kind: "action",
                },
            ]
        }
        if (catIdx === updatesCategory)
            return updateRows()
        // System
        const langOpts = coreSettings.options("language")
        return [
            {
                id: "language",
                label: tr("settings.language"),
                value: safeLabel(langOpts, coreSettings.value("language")),
                kind: "core_cycle",
                count: langOpts.length,
                index: coreSettings.value("language"),
            },
            {
                id: "htpc.quit",
                label: tr("htpc.settings.quit"),
                value: "",
                kind: "action",
            },
        ]
    }

    readonly property int updatesCategory: 5

    // The Updates tab: the version installed, the channel, the check, and — when there is a new
    // version — the way to it. Where this copy can replace itself (the AppImage, the Windows
    // installer, the macOS `.app`) that is "Update now", its progress, and "Restart now"; anywhere
    // else, or when it failed, the release page.
    function updateRows() {
        const channels = coreSettings.options("atualizacoes.canal")
        const channel = coreSettings.value("atualizacoes.canal")
        const rows = [
            {
                id: "update.version",
                label: tr("settings.updates.version").replace("{version}", coreSettings.emulatorVersion()),
                value: "",
                kind: "info",
            },
            {
                id: "atualizacoes.canal",
                label: tr("settings.updates.channel"),
                value: safeLabel(channels, channel),
                kind: "core_cycle",
                count: channels.length,
                index: channel,
            },
            {
                id: "atualizacoes.ao_abrir",
                label: tr("settings.updates.on_start"),
                value: coreSettings.value("atualizacoes.ao_abrir") ? tr("controls.port.on") : tr("common.off"),
                kind: "core_bool",
            },
            {
                id: "update.check",
                label: tr("settings.updates.check"),
                value: coreSettings.updateStatus(),
                kind: "action",
            },
        ]
        if (coreSettings.updatePage() === "")
            return rows
        // 0 none, 1 downloading, 2 installing, 3 ready, 4 failed. See `updateStep`.
        const step = notices.updateStep()
        if (step === 1 || step === 2) {
            const fraction = notices.updateFraction()
            rows.push({
                id: "update.progress",
                label: notices.updateText(),
                value: fraction >= 0 ? Math.round(fraction * 100) + "%" : "",
                kind: "info",
            })
        } else if (step === 3) {
            rows.push({ id: "update.restart", label: tr("update.restart"), value: "", kind: "action" })
        } else if (step === 0 && notices.selfUpdates()) {
            rows.push({ id: "update.install", label: tr("update.install"), value: "", kind: "action" })
        } else {
            rows.push({
                id: "update.download",
                label: tr("update.download"),
                value: step === 4 ? notices.updateText() : "",
                kind: "action",
            })
        }
        return rows
    }

    function applyRow(idx, dir) {
        const rows = rowsForCategory(categoryIndex)
        if (idx < 0 || idx >= rows.length)
            return
        rowIndex = idx
        const row = rows[idx]
        const step = dir < 0 ? -1 : 1
        // A line that only says something: the installed version, the download's progress.
        if (row.kind === "info")
            return
        // The rows that open something make their own sound.
        if (row.id !== "library.roms_dir" && row.id !== "htpc.quit")
            HtpcController.playSound("toggle")

        if (row.id === "htpc.battery_percent") {
            HtpcController.toggleBatteryPercent()
        } else if (row.id === "htpc.controller_light") {
            HtpcController.toggleControllerLight()
        } else if (row.id === "htpc.pad") {
            const next = (row.index + step + row.count) % row.count
            HtpcController.setPlayerPad(row.port, next - 1)
        } else if (row.id === "htpc.ui_sounds") {
            HtpcController.toggleUiSounds()
        } else if (row.id === "htpc.ui_sound_volume") {
            HtpcController.setUiSoundVolume(Math.max(0, Math.min(100, row.index + step * 10)))
        } else if (row.id === "htpc.music") {
            HtpcController.toggleMusic()
        } else if (row.id === "htpc.music_volume") {
            HtpcController.setMusicVolume(Math.max(0, Math.min(100, row.index + step * 5)))
        } else if (row.id === "htpc.theme" && row.count > 0) {
            HtpcController.selectTheme((row.index + step + row.count) % row.count)
        } else if (row.id === "htpc.palette" && row.count > 0) {
            HtpcController.selectPalette((row.index + step + row.count) % row.count)
        } else if (row.id === "htpc.accent" && row.count > 0) {
            HtpcController.selectAccent((row.index + step + row.count) % row.count)
        } else if (row.id === "htpc.prompts" && row.count > 0) {
            HtpcController.selectPrompt((row.index + step + row.count) % row.count)
        } else if (row.id === "htpc.overscan") {
            const next = Math.max(0, Math.min(8, row.index + step))
            HtpcController.setOverscan(next)
        } else if (row.id === "htpc.reload_themes") {
            host.reloadActiveTheme()
            host.showToast(tr("htpc.settings.theme_reload"), false)
        } else if (row.id === "htpc.quick_combo" && row.count > 0) {
            HtpcController.selectQuickCombo((row.index + step + row.count) % row.count)
        } else if (row.id === "htpc.port0_device") {
            const dev = HtpcController.togglePort0Device()
            host.showToast(tr("htpc.quick.device").replace("{device}", dev), false)
        } else if (row.id === "htpc.dpad_to_axes") {
            HtpcController.togglePort0DpadToAxes()
        } else if (row.id === "library.roms_dir") {
            host.openFolderPicker()
        } else if (row.id === "library.rescan") {
            library.searchAgain()
            host.showToast(library.count, false)
        } else if (row.id === "htpc.quit") {
            Qt.quit()
        } else if (row.id === "update.check") {
            coreSettings.checkForUpdates()
        } else if (row.id === "update.install") {
            notices.installUpdate()
        } else if (row.id === "update.restart") {
            // Saves the settings first; there is no coming back from here.
            notices.restartIntoNewVersion()
        } else if (row.id === "update.download") {
            Qt.openUrlExternally(coreSettings.updatePage())
        } else if (row.kind === "core_bool") {
            const cur = !!coreSettings.value(row.id)
            coreSettings.define(row.id, !cur)
            if (row.id === "game_names_from_file")
                library.rebuild()
        } else if (row.kind === "core_cycle" && row.count > 0) {
            const next = (row.index + step + row.count) % row.count
            coreSettings.define(row.id, next)
            if (row.id === "language") {
                Language.reload()
                library.rebuild()
                HtpcController.syncAfterGlobalChange()
            }
        } else if (row.kind === "volume") {
            const next = Math.max(0, Math.min(100, row.index + step * 5))
            coreSettings.define("audio.volume", next)
        }
        revision += 1
    }

    function handleCommand(code) {
        const cats = categories()
        const rows = rowsForCategory(categoryIndex)
        if (code === 8) {
            direction = -1
            categoryIndex = (categoryIndex - 1 + cats.length) % cats.length
            rowIndex = 0
            HtpcController.playSound("tab")
        } else if (code === 9) {
            direction = 1
            categoryIndex = (categoryIndex + 1) % cats.length
            rowIndex = 0
            HtpcController.playSound("tab")
        } else if (code === 0 && rows.length > 0) {
            rowIndex = (rowIndex - 1 + rows.length) % rows.length
            HtpcController.playSound("navigate")
        } else if (code === 1 && rows.length > 0) {
            rowIndex = (rowIndex + 1) % rows.length
            HtpcController.playSound("navigate")
        } else if (code === 2) {
            applyRow(rowIndex, -1)
        } else if (code === 3 || code === 4) {
            applyRow(rowIndex, 1)
        } else if (code === 5) {
            host.closeSettings()
        }
    }

    // -------------------------------------------------------------------------
    // The screen: the categories as tabs across the top, switched with the bumpers, and the
    // chosen category's options in a column below. Every size is in 1080p pixels times `u`.
    // -------------------------------------------------------------------------
    readonly property real u: Math.max(0.5, height / 1080)
    // Which way the last category change went (-1 left, 1 right): the options slide in from it.
    property int direction: 1

    onCategoryIndexChanged: {
        listView.positionViewAtBeginning()
        enter.restart()
    }

    function onOff(value) {
        if (value === tr("controls.port.on"))
            return 1
        if (value === tr("common.off"))
            return 0
        return -1
    }

    // The Lucide glyphs of the categories (the font `zeebx-qt` embeds, see `tools/icons.py`).
    readonly property var icons: [0xe0ff, 0xe247, 0xe11d, 0xe1ab, 0xe0df, 0xe0b2, 0xe154]

    FontLoader {
        id: iconFont
        source: "qrc:/zeebx/lucide.ttf"
    }

    gradient: Gradient {
        GradientStop { position: 0.0; color: HtpcController.bgAltColor }
        GradientStop { position: 0.45; color: HtpcController.bgColor }
        GradientStop { position: 1.0; color: HtpcController.bgColor }
    }

    // Header: the title, and the way back.
    Item {
        x: 64 * settingsView.u
        y: 40 * settingsView.u
        width: parent.width - 128 * settingsView.u
        height: 64 * settingsView.u

        Column {
            anchors.verticalCenter: parent.verticalCenter

            Text {
                text: settingsView.tr("htpc.settings.title")
                color: HtpcController.textColor
                font.pixelSize: 40 * settingsView.u
                font.weight: Font.Bold
            }
            Text {
                text: settingsView.tr("htpc.settings.shared_hint")
                color: HtpcController.mutedColor
                font.pixelSize: 16 * settingsView.u
            }
        }

        PromptHint {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            buttons: ["east"]
            text: settingsView.tr("htpc.prompt.back")
            size: 34 * settingsView.u
            onClicked: host.closeSettings()
        }
    }

    // The tabs, with the bumpers that switch them at each end and a pill that slides to the
    // chosen one.
    Item {
        id: tabBar
        anchors.horizontalCenter: parent.horizontalCenter
        y: 140 * settingsView.u
        width: tabRow.width
        height: 64 * settingsView.u

        Rectangle {
            id: tabPill
            readonly property Item target: tabRepeater.count > settingsView.categoryIndex
                ? tabRepeater.itemAt(settingsView.categoryIndex) : null
            x: target ? tabRow.x + tabs.x + target.x : 0
            width: target ? target.width : 0
            height: parent.height
            radius: height / 2
            color: HtpcController.accentColor
            Behavior on x { NumberAnimation { duration: 280; easing.type: Easing.OutCubic } }
            Behavior on width { NumberAnimation { duration: 280; easing.type: Easing.OutCubic } }
        }

        Row {
            id: tabRow
            height: parent.height
            spacing: 18 * settingsView.u

            ButtonGlyph {
                anchors.verticalCenter: parent.verticalCenter
                button: "left_shoulder"
                size: 36 * settingsView.u
            }

            Row {
                id: tabs
                height: parent.height
                spacing: 6 * settingsView.u

                Repeater {
                    id: tabRepeater
                    model: settingsView.dependsOn([Language.version], settingsView.categories())

                    Item {
                        readonly property bool active: index === settingsView.categoryIndex
                        height: tabs.height
                        width: tabContent.width + 44 * settingsView.u

                        Row {
                            id: tabContent
                            anchors.centerIn: parent
                            spacing: 10 * settingsView.u

                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                font.family: iconFont.name
                                font.pixelSize: 24 * settingsView.u
                                text: String.fromCharCode(settingsView.icons[index] || 0)
                                color: parent.parent.active ? HtpcController.accentTextColor : HtpcController.mutedColor
                                Behavior on color { ColorAnimation { duration: 200 } }
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: modelData.label
                                color: parent.parent.active ? HtpcController.accentTextColor : HtpcController.mutedColor
                                font.pixelSize: 21 * settingsView.u
                                font.weight: parent.parent.active ? Font.Bold : Font.DemiBold
                                Behavior on color { ColorAnimation { duration: 200 } }
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            onClicked: {
                                if (index === settingsView.categoryIndex)
                                    return
                                settingsView.direction = index > settingsView.categoryIndex ? 1 : -1
                                settingsView.categoryIndex = index
                                settingsView.rowIndex = 0
                                HtpcController.playSound("tab")
                            }
                        }
                    }
                }
            }

            ButtonGlyph {
                anchors.verticalCenter: parent.verticalCenter
                button: "right_shoulder"
                size: 36 * settingsView.u
            }
        }
    }

    // The chosen category's options.
    Item {
        id: content
        anchors.horizontalCenter: parent.horizontalCenter
        y: 250 * settingsView.u
        width: Math.min(parent.width - 160 * settingsView.u, 1240 * settingsView.u)
        height: parent.height - y - 110 * settingsView.u

        // A new category slides in from the side the bumper went to.
        ParallelAnimation {
            id: enter
            NumberAnimation {
                target: slide; property: "x"
                from: settingsView.direction * 90 * settingsView.u; to: 0
                duration: 320; easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: content; property: "opacity"
                from: 0; to: 1
                duration: 240; easing.type: Easing.OutCubic
            }
        }

        transform: Translate { id: slide }

        ListView {
            id: listView
            anchors.fill: parent
            clip: true
            spacing: 12 * settingsView.u
            currentIndex: settingsView.rowIndex
            highlightMoveDuration: 180
            highlightResizeDuration: 0
            preferredHighlightBegin: height * 0.2
            preferredHighlightEnd: height * 0.8
            highlightRangeMode: ListView.ApplyRange
            boundsBehavior: Flickable.StopAtBounds
            model: settingsView.dependsOn(
                [Language.version, HtpcController.themeVersion, coreSettings.version, settingsView.revision, settingsView.categoryIndex],
                settingsView.rowsForCategory(settingsView.categoryIndex)
            )

            // The focus: it glides from row to row instead of jumping.
            highlight: Rectangle {
                radius: 16 * settingsView.u
                color: HtpcController.accentSoftColor
                border.width: 3 * settingsView.u
                border.color: HtpcController.accentColor
            }

            delegate: Item {
                id: row
                readonly property bool focused: index === settingsView.rowIndex
                readonly property int switchState: settingsView.onOff(modelData.value)
                readonly property bool cycles: modelData.kind === "cycle" || modelData.kind === "core_cycle"
                width: listView.width
                height: 78 * settingsView.u

                Rectangle {
                    anchors.fill: parent
                    radius: 16 * settingsView.u
                    color: row.focused ? "transparent" : HtpcController.surfaceColor
                    border.width: row.focused ? 0 : 1
                    border.color: HtpcController.borderColor
                }

                Text {
                    anchors.left: parent.left
                    anchors.leftMargin: 28 * settingsView.u
                    anchors.right: valueArea.left
                    anchors.rightMargin: 24 * settingsView.u
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.label
                    color: HtpcController.textColor
                    font.pixelSize: 23 * settingsView.u
                    font.weight: row.focused ? Font.DemiBold : Font.Normal
                    elide: Text.ElideRight
                }

                Item {
                    id: valueArea
                    anchors.right: parent.right
                    anchors.rightMargin: 24 * settingsView.u
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(row.width * 0.55, valueRow.implicitWidth)
                    height: parent.height

                    Row {
                        id: valueRow
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 14 * settingsView.u

                        // On / off: a switch.
                        Rectangle {
                            visible: row.switchState >= 0
                            anchors.verticalCenter: parent.verticalCenter
                            width: 72 * settingsView.u
                            height: 38 * settingsView.u
                            radius: height / 2
                            color: row.switchState === 1 ? HtpcController.accentColor : Qt.rgba(1, 1, 1, 0.14)
                            Behavior on color { ColorAnimation { duration: 160 } }

                            Rectangle {
                                width: parent.height - 8 * settingsView.u
                                height: width
                                radius: width / 2
                                y: 4 * settingsView.u
                                x: row.switchState === 1 ? parent.width - width - 4 * settingsView.u : 4 * settingsView.u
                                color: "#ffffff"
                                Behavior on x { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
                            }
                        }

                        // A volume: how full, and the number.
                        Rectangle {
                            visible: modelData.kind === "volume"
                            anchors.verticalCenter: parent.verticalCenter
                            width: 260 * settingsView.u
                            height: 10 * settingsView.u
                            radius: height / 2
                            color: Qt.rgba(1, 1, 1, 0.14)

                            Rectangle {
                                width: parent.width * Math.max(0, Math.min(100, modelData.index || 0)) / 100
                                height: parent.height
                                radius: height / 2
                                color: HtpcController.accentColor
                                Behavior on width { NumberAnimation { duration: 140 } }
                            }
                        }

                        Text {
                            visible: row.cycles && row.focused
                            anchors.verticalCenter: parent.verticalCenter
                            text: "‹"
                            color: HtpcController.accentColor
                            font.pixelSize: 34 * settingsView.u
                            font.weight: Font.Bold
                        }

                        // Everything else: the value, as a chip.
                        Rectangle {
                            visible: row.switchState < 0 && modelData.value !== ""
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.min(valueText.implicitWidth + 32 * settingsView.u, row.width * 0.45)
                            height: 44 * settingsView.u
                            radius: 12 * settingsView.u
                            color: row.cycles ? Qt.rgba(1, 1, 1, row.focused ? 0.12 : 0.06) : "transparent"

                            Text {
                                id: valueText
                                anchors.centerIn: parent
                                width: parent.width - 24 * settingsView.u
                                horizontalAlignment: Text.AlignHCenter
                                elide: Text.ElideMiddle
                                text: modelData.value
                                color: row.focused ? HtpcController.textColor : HtpcController.mutedColor
                                font.pixelSize: 20 * settingsView.u
                                font.weight: Font.DemiBold
                            }
                        }

                        Text {
                            visible: (row.cycles && row.focused) || modelData.kind === "action" && row.switchState < 0
                            anchors.verticalCenter: parent.verticalCenter
                            text: "›"
                            color: row.cycles ? HtpcController.accentColor : HtpcController.mutedColor
                            font.pixelSize: 34 * settingsView.u
                            font.weight: Font.Bold
                        }
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: settingsView.applyRow(index, 1)
                }
            }
        }
    }

    // Footer: what the buttons do here.
    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 84 * settingsView.u
        color: Qt.rgba(0, 0, 0, 0.25)

        Row {
            anchors.verticalCenter: parent.verticalCenter
            x: 64 * settingsView.u
            spacing: 40 * settingsView.u

            PromptHint {
                buttons: ["south"]
                text: settingsView.tr("htpc.prompt.change")
                size: 34 * settingsView.u
            }
            PromptHint {
                buttons: ["dpad"]
                text: settingsView.tr("htpc.prompt.change")
                size: 34 * settingsView.u
            }
            PromptHint {
                buttons: ["left_shoulder", "right_shoulder"]
                text: settingsView.tr("htpc.prompt.category")
                size: 34 * settingsView.u
            }
            PromptHint {
                buttons: ["east"]
                text: settingsView.tr("htpc.prompt.back")
                size: 34 * settingsView.u
            }
        }
    }
}
