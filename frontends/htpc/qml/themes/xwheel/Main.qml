import QtQuick
import QtQuick.Window

import zeebx
import zeebx.htpc

// Built-in default HTPC theme: X-Wheel. Its design system is in `ui/design-system/xwheel/`.
//
// Also serves as the reference implementation of the Zeebx HTPC community theme contract:
// receives `library`, `htpc` (HtpcController) and `host` (HtpcMain), reads all colors from
// `htpc.*` so per-theme palettes and accent overrides apply automatically, responds to unified
// gamepad/keyboard commands through `handleCommand(code)`, shows the pad's own buttons with
// `PromptHint`/`ButtonGlyph`, and gives sound to what it does with `htpc.playSound(cue)`.
//
// The look follows the console's Z-Wheel: the games turn on a wheel. Here the wheel is drawn
// behind the stage and turns one notch per game, the covers stand on it with their reflection,
// and the chosen game's name and description sit in the corner in large type, readable from the
// couch.
Item {
    id: theme

    property var library: null
    property var htpc: HtpcController
    property var host: null

    // 0 = All games, 1 = Favorites
    property int activeTab: 0
    // The library rows the tab shows, in order: every row for All, the starred ones for
    // Favorites. Everything below reads the games through `line(k)`, which maps into it.
    property var view: []
    // Where each tab's cursor was, so going back to a tab finds the same game.
    property var cursors: [0, 0]
    property int cursor: 0
    property real position: 0
    property int total: 0
    property int version: 0
    property date now: new Date()
    // Starting a game: the cover comes forward and the screen fades out before `launchGame`.
    property bool launching: false

    // Every size is in 1080p pixels times `u`: the same layout on a 720p TV and on a 4K one.
    readonly property real u: Math.max(0.5, height / 1080)

    // Files from the user's own Z-Wheel package, empty when there is none: Zeebx ships none of
    // them, and every element below that uses one has a drawn fallback. Read once — the package
    // only changes from the settings, which rebuild the theme.
    readonly property bool zwheel: htpc.zwheelAvailable()
    readonly property string zwheelBackdrop: zwheel ? htpc.zwheelAsset("stage_background.bmp") : ""
    readonly property string zwheelOpening: zwheel ? htpc.zwheelAsset("opening_low.gif") : ""

    function dependsOn(versions, value) {
        return value
    }

    function tr(keyId) {
        return dependsOn([Language.version], Language.text(keyId))
    }

    function line(k) {
        return total > 0 ? view[((k % total) + total) % total] : 0
    }

    // Rebuilds the tab's rows: after a scan, a tab change, or a favorite marked or unmarked.
    function refreshModel() {
        if (!library)
            return
        const rows = []
        if (activeTab === 1) {
            const favorites = library.favoriteLines()
            for (let i = 0; i < favorites.length; i++)
                rows.push(favorites[i])
        } else {
            const count = library.lines()
            for (let i = 0; i < count; i++)
                rows.push(i)
        }
        view = rows
        total = rows.length
        if (total === 0) {
            cursor = 0
            position = 0
        }
        version += 1
    }

    onLibraryChanged: refreshModel()
    onVisibleChanged: if (visible) launching = false

    Connections {
        target: theme.library
        ignoreUnknownSignals: true
        function onModelReset() {
            theme.refreshModel()
        }
    }

    Timer {
        interval: 10000
        repeat: true
        running: theme.visible
        onTriggered: theme.now = new Date()
    }

    // Smooth damped spring chasing `cursor` (60/120fps on GPU).
    FrameAnimation {
        running: theme.visible && theme.position !== theme.cursor
        onTriggered: {
            const dt = Math.min(frameTime, 0.1)
            theme.position += (theme.cursor - theme.position) * (1 - Math.exp(-dt * 12))
            if (Math.abs(theme.cursor - theme.position) < 0.002)
                theme.position = theme.cursor
        }
    }

    function step(delta) {
        if (total === 0) {
            htpc.playSound("error")
            return
        }
        cursor += delta
        htpc.playSound("move")
    }

    function launch() {
        if (launching || !host)
            return
        if (total === 0) {
            htpc.playSound("error")
            return
        }
        launching = true
        htpc.playSound("launch")
        launchDelay.restart()
    }

    Timer {
        id: launchDelay
        interval: 420
        onTriggered: {
            theme.host.launchGame(theme.line(theme.cursor))
            // A game that did not open leaves the library on screen: bring it back.
            if (theme.visible)
                theme.launching = false
        }
    }

    // The stage leaves towards one side and the other tab's comes in from the other.
    function switchTab() {
        if (tabSwitch.running)
            return
        tabSwitch.direction = activeTab === 0 ? 1 : -1
        tabSwitch.restart()
        htpc.playSound("tab")
    }

    function changeTab() {
        const saved = cursors.slice()
        saved[activeTab] = cursor
        cursors = saved
        activeTab = activeTab === 0 ? 1 : 0
        refreshModel()
        cursor = total > 0 ? cursors[activeTab] : 0
        position = cursor
    }

    SequentialAnimation {
        id: tabSwitch
        property int direction: 1
        ParallelAnimation {
            NumberAnimation { target: library0; property: "opacity"; to: 0; duration: 140; easing.type: Easing.InCubic }
            NumberAnimation { target: stageShift; property: "x"; to: -tabSwitch.direction * 120 * theme.u; duration: 140; easing.type: Easing.InCubic }
        }
        ScriptAction { script: theme.changeTab() }
        ParallelAnimation {
            NumberAnimation { target: library0; property: "opacity"; to: 1; duration: 260; easing.type: Easing.OutCubic }
            NumberAnimation { target: stageShift; property: "x"; from: tabSwitch.direction * 120 * theme.u; to: 0; duration: 320; easing.type: Easing.OutCubic }
        }
    }

    // X marks or unmarks the chosen game; the host saves it, says so and refreshes the rows.
    function toggleFavorite() {
        if (total === 0 || !host) {
            htpc.playSound("error")
            return
        }
        if (host.toggleFavorite(line(cursor)))
            starBurst.restart()
    }

    function handleCommand(code) {
        // Any button skips the opening, and does nothing else: the press that skips it must not
        // also launch the game under it.
        if (opening.visible) {
            opening.finish()
            return
        }
        if (launching)
            return
        switch (code) {
        case 2: // Left
            step(-1)
            break
        case 3: // Right
            step(1)
            break
        case 4: // Confirm / Play
            launch()
            break
        case 6: // Action X / Favorite
            toggleFavorite()
            break
        case 7: // Action Y / Details
            if (total > 0 && host) {
                host.openDetails(line(cursor))
            }
            break
        case 8: // L1 / TabPrev
        case 9: // R1 / TabNext
            switchTab()
            break
        }
    }

    readonly property var currentGame: dependsOn(
        [version, cursor, activeTab],
        (library && total > 0) ? library.item(line(cursor)) : ({})
    )

    // -------------------------------------------------------------------------
    // Backdrop: the palette, the Z-Wheel's stage, the wheel and a soft light on the stage
    // -------------------------------------------------------------------------
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: htpc.bgAltColor }
            GradientStop { position: 0.55; color: htpc.bgColor }
            GradientStop { position: 1.0; color: htpc.bgColor }
        }
    }

    Image {
        anchors.fill: parent
        source: theme.zwheelBackdrop
        visible: source != ""
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        opacity: 0.28
    }

    // The light the covers stand in: a wide accent glow, brightest behind the chosen game.
    Canvas {
        id: glow
        width: parent.width
        height: parent.height
        property color tint: htpc.accentColor
        onTintChanged: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            const cx = width / 2, cy = height * 0.47
            const r = Math.max(width, height) * 0.42
            const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, r)
            g.addColorStop(0, Qt.rgba(tint.r, tint.g, tint.b, 0.30))
            g.addColorStop(0.45, Qt.rgba(tint.r, tint.g, tint.b, 0.10))
            g.addColorStop(1, Qt.rgba(tint.r, tint.g, tint.b, 0))
            ctx.fillStyle = g
            ctx.fillRect(0, 0, width, height)
        }
    }

    // The wheel. One notch (3°) per game: scrolling turns it, as the console's wheel turns.
    // Drawn once; turning is the item's rotation, which costs the GPU nothing.
    Canvas {
        id: wheel
        readonly property real centerY: theme.height * 1.14
        width: theme.height * 1.80
        height: width
        x: (theme.width - width) / 2
        y: centerY - height / 2
        rotation: -theme.position * 3
        antialiasing: true
        property color ink: htpc.textColor
        property color accent: htpc.accentColor
        onInkChanged: requestPaint()
        onAccentChanged: requestPaint()
        onWidthChanged: requestPaint()
        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            const c = width / 2
            const r = c - 4
            const ink = (a) => Qt.rgba(wheel.ink.r, wheel.ink.g, wheel.ink.b, a)
            const acc = (a) => Qt.rgba(wheel.accent.r, wheel.accent.g, wheel.accent.b, a)
            ctx.lineCap = "round"
            // Rims.
            ctx.lineWidth = 2
            ctx.strokeStyle = ink(0.10)
            ctx.beginPath(); ctx.arc(c, c, r * 0.985, 0, Math.PI * 2); ctx.stroke()
            ctx.strokeStyle = ink(0.06)
            ctx.beginPath(); ctx.arc(c, c, r * 0.80, 0, Math.PI * 2); ctx.stroke()
            ctx.lineWidth = 1
            ctx.beginPath(); ctx.arc(c, c, r * 0.62, 0, Math.PI * 2); ctx.stroke()
            // Notches: one per game, a long accent one every ten.
            for (let i = 0; i < 120; i++) {
                const a = i * Math.PI * 2 / 120
                const major = i % 10 === 0
                const r0 = r * (major ? 0.905 : 0.935)
                const r1 = r * 0.965
                ctx.strokeStyle = major ? acc(0.55) : ink(0.16)
                ctx.lineWidth = major ? 4 : 2
                ctx.beginPath()
                ctx.moveTo(c + Math.cos(a) * r0, c + Math.sin(a) * r0)
                ctx.lineTo(c + Math.cos(a) * r1, c + Math.sin(a) * r1)
                ctx.stroke()
            }
            // Spokes, faint, between the rims.
            ctx.strokeStyle = ink(0.05)
            ctx.lineWidth = 2
            for (let i = 0; i < 24; i++) {
                const a = i * Math.PI * 2 / 24 + Math.PI / 120
                ctx.beginPath()
                ctx.moveTo(c + Math.cos(a) * r * 0.62, c + Math.sin(a) * r * 0.62)
                ctx.lineTo(c + Math.cos(a) * r * 0.80, c + Math.sin(a) * r * 0.80)
                ctx.stroke()
            }
        }
    }

    // Darker at the top and the bottom, where the text sits.
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, 0.45) }
            GradientStop { position: 0.16; color: Qt.rgba(0, 0, 0, 0) }
            GradientStop { position: 0.62; color: Qt.rgba(0, 0, 0, 0) }
            GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.62) }
        }
    }

    // -------------------------------------------------------------------------
    // Top bar: brand, tabs, controller and clock
    // -------------------------------------------------------------------------
    Item {
        id: topBar
        x: 56 * theme.u
        y: 36 * theme.u
        width: parent.width - 112 * theme.u
        height: 56 * theme.u

        Row {
            id: brand
            anchors.verticalCenter: parent.verticalCenter
            spacing: 14 * theme.u

            Image {
                anchors.verticalCenter: parent.verticalCenter
                source: "qrc:/zeebx/zeebx.png"
                width: 44 * theme.u
                height: width
                fillMode: Image.PreserveAspectFit
                smooth: true
                mipmap: true
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter
                spacing: -2 * theme.u

                Text {
                    text: "ZEEBX"
                    color: htpc.textColor
                    font.pixelSize: 26 * theme.u
                    font.weight: Font.Black
                    font.letterSpacing: 5 * theme.u
                }
                Text {
                    text: theme.tr("htpc.badge")
                    color: htpc.accentColor
                    font.pixelSize: 12 * theme.u
                    font.weight: Font.Bold
                    font.letterSpacing: 4 * theme.u
                }
            }
        }

        // Tabs, with the bumpers that switch them and a bar that slides to the chosen one.
        Row {
            id: tabs
            anchors.left: brand.right
            anchors.leftMargin: 64 * theme.u
            anchors.verticalCenter: parent.verticalCenter
            spacing: 22 * theme.u

            ButtonGlyph {
                anchors.verticalCenter: parent.verticalCenter
                button: "left_shoulder"
                size: 30 * theme.u
                opacity: 0.85
            }

            Repeater {
                id: tabRepeater
                model: [theme.tr("htpc.tab.all"), theme.tr("htpc.tab.favorites")]

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData
                    color: index === theme.activeTab ? htpc.textColor : htpc.mutedColor
                    font.pixelSize: 24 * theme.u
                    font.weight: index === theme.activeTab ? Font.DemiBold : Font.Normal
                    Behavior on color { ColorAnimation { duration: 160 } }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: if (theme.activeTab !== index) theme.switchTab()
                    }
                }
            }

            ButtonGlyph {
                anchors.verticalCenter: parent.verticalCenter
                button: "right_shoulder"
                size: 30 * theme.u
                opacity: 0.85
            }
        }

        Rectangle {
            readonly property Item target: tabRepeater.count > theme.activeTab ? tabRepeater.itemAt(theme.activeTab) : null
            x: target ? tabs.x + target.x : 0
            width: target ? target.width : 0
            y: tabs.y + tabs.height + 4 * theme.u
            height: 4 * theme.u
            radius: height / 2
            color: htpc.accentColor
            Behavior on x { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
            Behavior on width { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
        }

        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 28 * theme.u

            // The controller in the player's hands, with its own button as the icon.
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                height: 46 * theme.u
                width: padRow.implicitWidth + 30 * theme.u
                radius: height / 2
                color: Qt.rgba(0, 0, 0, 0.28)
                border.width: 1
                border.color: Qt.rgba(1, 1, 1, 0.10)

                Row {
                    id: padRow
                    anchors.centerIn: parent
                    spacing: 12 * theme.u

                    ButtonGlyph {
                        anchors.verticalCenter: parent.verticalCenter
                        button: htpc.controllerName !== "" ? "south" : "dpad"
                        size: 28 * theme.u
                    }

                    Column {
                        anchors.verticalCenter: parent.verticalCenter

                        Text {
                            text: htpc.controllerName !== "" ? htpc.controllerName : htpc.controllerStatus
                            color: htpc.textColor
                            font.pixelSize: 16 * theme.u
                            font.weight: Font.DemiBold
                            width: Math.min(implicitWidth, 280 * theme.u)
                            elide: Text.ElideRight
                        }
                        Text {
                            visible: htpc.controllerName !== ""
                            text: htpc.controllerStatus
                            color: htpc.mutedColor
                            font.pixelSize: 12 * theme.u
                        }
                    }

                    // Player 1's pad's battery, when it says: icon and color, the percentage
                    // when the player asked for it.
                    BatteryIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        state: htpc.batteryState
                        level: htpc.batteryLevel
                        showPercent: htpc.batteryPercentShown
                        size: 16 * theme.u
                    }
                }
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter

                Text {
                    anchors.right: parent.right
                    text: Qt.formatTime(theme.now, "HH:mm")
                    color: htpc.textColor
                    font.pixelSize: 34 * theme.u
                    font.weight: Font.Light
                }
                Text {
                    anchors.right: parent.right
                    text: theme.now.toLocaleDateString(Qt.locale(), "ddd, d MMM")
                    color: htpc.mutedColor
                    font.pixelSize: 13 * theme.u
                    font.capitalization: Font.AllUppercase
                    font.letterSpacing: 1.5 * theme.u
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Tab 0: the logo wheel, the stage of covers and the chosen game's card
    // -------------------------------------------------------------------------
    Item {
        id: library0
        anchors.fill: parent
        // Both tabs use this stage; `tabSwitch` slides it out and back in when the tab changes.
        transform: Translate { id: stageShift }

        // The logos, as the console's wheel shows them: a strip that turns with the covers.
        Item {
            id: reel
            x: 56 * theme.u
            width: parent.width - 112 * theme.u
            y: 128 * theme.u
            height: 84 * theme.u
            visible: theme.total > 0

            Repeater {
                model: 13

                Rectangle {
                    id: panel
                    readonly property int k: Math.round(theme.position) - 6 + index
                    readonly property real angle: (k - theme.position) * 0.30
                    readonly property real front: Math.cos(angle)
                    readonly property var game: theme.dependsOn(
                        [theme.version],
                        (theme.library && theme.total > 0) ? theme.library.item(theme.line(k)) : ({})
                    )
                    readonly property bool chosen: k === theme.cursor
                        && Math.abs(theme.position - theme.cursor) < 0.5
                    // The game's own icon, from its `.mif` — every game has one, in roughly the
                    // proportion of this tile (at most 65×42). Not the Z-Wheel's slide banners:
                    // only twelve games have one, and they are the publishers' marks, squeezed
                    // into a 64×64 texture the 3D stage stretches.
                    readonly property bool hasIcon: game.icon !== undefined && game.icon !== ""
                    // The tile takes the icon's own proportion — most are close to square, some
                    // wider —, so the icon fills it edge to edge instead of sitting between bars.
                    readonly property real aspect: hasIcon && iconImage.sourceSize.height > 0
                        ? Math.max(0.8, Math.min(2.2, iconImage.sourceSize.width / iconImage.sourceSize.height))
                        : 1.75

                    visible: Math.abs(angle) < Math.PI / 2 * 0.92
                    z: 10 - Math.abs(angle)
                    height: reel.height * (chosen ? 0.98 : 0.74) * (0.75 + 0.25 * front)
                    width: height * aspect * (0.55 + 0.45 * front)
                    x: reel.width / 2 + reel.width * 0.47 * Math.sin(angle) - width / 2
                    y: (reel.height - height) / 2
                    radius: 8 * theme.u
                    color: hasIcon ? "#0b0d12" : Qt.rgba(1, 1, 1, 0.07)
                    border.width: chosen ? 3 * theme.u : 1
                    border.color: chosen ? htpc.accentColor : Qt.rgba(1, 1, 1, 0.14)
                    opacity: chosen ? 1 : 0.18 + 0.6 * front * front
                    Behavior on height { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }

                    Image {
                        id: iconImage
                        anchors.fill: parent
                        anchors.margins: panel.chosen ? 3 * theme.u : 1
                        visible: panel.hasIcon
                        source: visible ? panel.game.icon : ""
                        fillMode: Image.PreserveAspectCrop
                        // The icons are a few dozen pixels: smoothing keeps them from turning into
                        // blocks at TV size, and no mipmaps, which only blur an image enlarged.
                        smooth: true
                    }
                    Text {
                        anchors.fill: parent
                        anchors.margins: 6 * theme.u
                        visible: !panel.hasIcon
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        font.pixelSize: 14 * theme.u
                        font.weight: Font.DemiBold
                        color: htpc.textColor
                        text: panel.game.title !== undefined ? panel.game.title : ""
                    }
                    // The chosen logo's marker, pointing at the cover below.
                    Rectangle {
                        visible: panel.chosen
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.top: parent.bottom
                        anchors.topMargin: 6 * theme.u
                        width: 34 * theme.u
                        height: 4 * theme.u
                        radius: height / 2
                        color: htpc.accentColor
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            if (panel.k === theme.cursor)
                                theme.launch()
                            else
                                theme.cursor = panel.k
                        }
                    }
                }
            }
        }

        // The stage: the chosen cover — or its 3D slide — with its neighbours.
        Item {
            id: boxStage
            anchors.left: parent.left
            anchors.right: parent.right
            y: 226 * theme.u
            height: 520 * theme.u

            // The chosen game's 3D slide from the user's Z-Wheel, when it has one, live in
            // place of its cover — as the Z-Wheel shows the featured games. Loaded only once
            // the cursor rests: scrolling through the list must not read and upload a scene
            // per game passed. Moving on drops the scene at once, so the next game's cover
            // never sits under the previous game's slide.
            Timer {
                id: sceneSettle
                interval: 350
                onTriggered: {
                    const line = theme.line(theme.cursor)
                    slide.folder = (theme.zwheel && theme.total > 0) ? htpc.zwheelSceneFolder(line) : ""
                    slide.line = slide.folder !== "" ? line : -1
                }
            }
            function dropScene() {
                slide.folder = ""
                slide.line = -1
                sceneSettle.restart()
            }
            Connections {
                target: theme
                function onCursorChanged() { boxStage.dropScene() }
                function onVersionChanged() { boxStage.dropScene() }
            }

            ZWheelScene {
                id: slide
                // The library row whose slide is shown, -1 for none: its cover steps aside.
                property int line: -1
                anchors.fill: parent
                // Over the side covers, as the stage is in front on the console.
                z: 30
                model: folder !== "" ? "slidemodel.qxm" : ""
                animation: folder !== "" ? "slideanim.qxa" : ""
                pixelRatio: Screen.devicePixelRatio
                // Hidden the moment the cursor leaves, not one frame later when the
                // next `advance` clears it: the cover comes back in that same frame.
                visible: ready && line !== -1
                opacity: visible ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: 250 } }
                onErrorChanged: if (error !== "") console.warn("Z-Wheel slide:", error)

                // Running even without a scene: the call after the folder is dropped is
                // what takes the old picture off and clears `ready`.
                FrameAnimation {
                    running: theme.visible && theme.zwheel
                    onTriggered: slide.advance(frameTime)
                }
            }

            // A favorite marked: a star bursts out of the chosen cover.
            Text {
                id: burst
                anchors.centerIn: parent
                anchors.verticalCenterOffset: -parent.height * 0.08
                z: 40
                text: "★"
                color: htpc.accentColor
                font.pixelSize: 220 * theme.u
                opacity: 0
                scale: 0.3
            }
            ParallelAnimation {
                id: starBurst
                NumberAnimation { target: burst; property: "scale"; from: 0.3; to: 1.7; duration: 560; easing.type: Easing.OutCubic }
                SequentialAnimation {
                    NumberAnimation { target: burst; property: "opacity"; from: 0; to: 0.95; duration: 90 }
                    NumberAnimation { target: burst; property: "opacity"; to: 0; duration: 470; easing.type: Easing.InQuad }
                }
            }

            // Three covers: the chosen one and one on each side. Five slots, so the cover
            // coming in and the one going out can fade during a scroll instead of popping.
            Repeater {
                model: 5

                Item {
                    id: box
                    readonly property int k: Math.round(theme.position) - 2 + index
                    readonly property real d: k - theme.position
                    readonly property real zoom: 1.0 / (1.0 + 0.40 * Math.abs(d))
                    readonly property real baseHeight: boxStage.height * 0.84
                    readonly property var game: theme.dependsOn(
                        [theme.version],
                        (theme.library && theme.total > 0) ? theme.library.item(theme.line(k)) : ({})
                    )
                    readonly property real aspect: coverImg.sourceSize.height > 0
                        ? coverImg.sourceSize.width / coverImg.sourceSize.height : 0.77
                    // How far a side cover sits from the centre: out towards the edges, to
                    // leave the chosen game's 3D slide — wider than a cover — room to move,
                    // but never so far that a side cover is cut off by the stage.
                    readonly property real sideWidth: baseHeight / 1.40 * aspect
                    readonly property real reach: Math.min(baseHeight * 1.18,
                        boxStage.width / 2 - sideWidth / 2 - 40 * theme.u)
                    readonly property bool chosen: Math.abs(d) < 0.5
                    // Its 3D slide is on the stage instead.
                    readonly property bool staged: chosen && slide.ready && slide.line === theme.line(k)

                    visible: theme.total > 0 && Math.abs(d) < 1.6
                    z: 20 - Math.abs(d)
                    height: baseHeight * zoom
                    width: Math.min(height * aspect, boxStage.width * 0.42)
                    x: boxStage.width / 2 + reach * (d < 0 ? -1 : 1) * Math.pow(Math.abs(d), 0.82) - width / 2
                    // Standing on the same floor line, whatever their size.
                    y: boxStage.height * 0.90 - height
                    // Full at the centre, dimmer at the sides, gone by 1.6 slots out. Under its
                    // slide the cover crossfades with the scene's own fade-in.
                    //
                    // **No animation of its own.** These items are slots: during a scroll the
                    // middle one starts showing the next game, and an opacity animating there
                    // made that game's cover blink out and fade back in.
                    opacity: (staged ? 1 - slide.opacity : 1)
                        * (Math.abs(d) <= 1 ? 1.0 - 0.38 * Math.abs(d)
                           : Math.max(0, 0.62 * (1.6 - Math.abs(d)) / 0.6))
                    scale: chosen && theme.launching ? 1.18 : 1
                    Behavior on scale { NumberAnimation { duration: 400; easing.type: Easing.InOutCubic } }

                    transform: Rotation {
                        origin.x: box.width / 2
                        origin.y: box.height / 2
                        axis { x: 0; y: 1; z: 0 }
                        angle: Math.max(-32, Math.min(32, -box.d * 18))
                    }

                    // The reflection on the floor: the cover upside down, fading in slices —
                    // a gradient mask would need a graphics effect Qt 6.4 does not have.
                    Item {
                        y: box.height + 3 * theme.u
                        width: box.width
                        height: box.height * 0.18
                        opacity: 0.26

                        Repeater {
                            model: 16

                            Item {
                                y: index * parent.height / 16
                                width: parent.width
                                height: parent.height / 16 + 1
                                clip: true
                                opacity: 1 - index / 16

                                Image {
                                    y: -index * parent.parent.height / 16
                                    width: box.width
                                    height: box.height
                                    source: coverImg.source
                                    fillMode: Image.PreserveAspectCrop
                                    smooth: true
                                    transform: Scale { yScale: -1; origin.y: box.height / 2 }
                                }
                            }
                        }
                    }

                    // Soft drop shadow.
                    Rectangle {
                        x: -6 * theme.u
                        y: 14 * theme.u * box.zoom
                        width: parent.width + 12 * theme.u
                        height: parent.height
                        radius: 14 * theme.u
                        color: "#5a000000"
                    }

                    // The accent's halo behind the chosen cover.
                    Rectangle {
                        visible: box.chosen
                        anchors.fill: parent
                        anchors.margins: -10 * theme.u
                        radius: 18 * theme.u
                        color: htpc.accentGlowColor
                        opacity: 0.55
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 8 * theme.u
                        color: htpc.surfaceSolidColor
                        clip: true

                        Image {
                            id: coverImg
                            anchors.fill: parent
                            source: box.game.cover !== undefined ? box.game.cover : ""
                            fillMode: Image.PreserveAspectCrop
                            smooth: !box.game.sharpCover
                            mipmap: !box.game.sharpCover
                        }

                        // The gloss of a plastic case.
                        Rectangle {
                            anchors.fill: parent
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.22) }
                                GradientStop { position: 0.38; color: Qt.rgba(1, 1, 1, 0.03) }
                                GradientStop { position: 0.39; color: Qt.rgba(1, 1, 1, 0.0) }
                                GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.16) }
                            }
                        }
                        // The case's spine, on the left edge.
                        Rectangle {
                            width: 5 * theme.u
                            height: parent.height
                            color: Qt.rgba(1, 1, 1, 0.16)
                        }
                    }

                    // The focus ring, a little away from the cover so it never hides the art.
                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: box.chosen ? -6 * theme.u : 0
                        radius: 12 * theme.u
                        color: "transparent"
                        border.width: box.chosen ? 4 * theme.u : 1
                        border.color: box.chosen ? htpc.accentColor : Qt.rgba(1, 1, 1, 0.12)
                    }

                    // A favorite's star, on the case's corner.
                    Rectangle {
                        visible: !!box.game.favorite
                        anchors.top: parent.top
                        anchors.right: parent.right
                        anchors.margins: -14 * theme.u
                        width: 46 * theme.u
                        height: width
                        radius: width / 2
                        color: htpc.accentColor
                        border.width: 3 * theme.u
                        border.color: htpc.bgColor

                        Text {
                            anchors.centerIn: parent
                            text: "★"
                            color: htpc.accentTextColor
                            font.pixelSize: 26 * theme.u
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            if (box.k === theme.cursor)
                                theme.launch()
                            else
                                theme.cursor = box.k
                        }
                    }
                }
            }
        }

        // The chosen game's card: title, rating and description, in the corner.
        Item {
            id: info
            visible: theme.total > 0
            x: 56 * theme.u
            width: parent.width - 112 * theme.u
            y: 788 * theme.u
            height: 170 * theme.u

            Rectangle {
                id: accentBar
                width: 6 * theme.u
                height: titleText.height * 0.78
                y: titleText.y + titleText.height * 0.11
                radius: width / 2
                color: htpc.accentColor
            }

            Text {
                id: titleText
                anchors.left: accentBar.right
                anchors.leftMargin: 18 * theme.u
                anchors.right: counter.left
                anchors.rightMargin: 40 * theme.u
                text: theme.currentGame.title !== undefined ? theme.currentGame.title : ""
                color: htpc.textColor
                font.pixelSize: 50 * theme.u
                font.weight: Font.Bold
                elide: Text.ElideRight
            }

            Row {
                id: metaRow
                anchors.left: titleText.left
                anchors.top: titleText.bottom
                anchors.topMargin: 10 * theme.u
                width: titleText.width
                spacing: 18 * theme.u

                Image {
                    id: ratingImg
                    visible: theme.currentGame.rating !== undefined && theme.currentGame.rating !== ""
                    source: visible ? theme.currentGame.rating : ""
                    height: 46 * theme.u
                    width: sourceSize.height > 0 ? height * sourceSize.width / sourceSize.height : height
                    fillMode: Image.PreserveAspectFit
                    smooth: true
                    mipmap: true
                }

                Text {
                    width: parent.width - (ratingImg.visible ? ratingImg.width + parent.spacing : 0)
                    text: theme.currentGame.description !== undefined ? theme.currentGame.description : ""
                    color: htpc.mutedColor
                    font.pixelSize: 21 * theme.u
                    lineHeight: 1.15
                    wrapMode: Text.Wrap
                    maximumLineCount: 3
                    elide: Text.ElideRight
                }
            }

            // Where the chosen game is in the library.
            Column {
                id: counter
                anchors.right: parent.right
                anchors.top: titleText.top
                spacing: 8 * theme.u

                Row {
                    anchors.right: parent.right
                    spacing: 6 * theme.u

                    Text {
                        anchors.baseline: totalText.baseline
                        text: String(theme.line(theme.cursor) + 1).padStart(String(theme.total).length, "0")
                        color: htpc.textColor
                        font.pixelSize: 44 * theme.u
                        font.weight: Font.Light
                    }
                    Text {
                        id: totalText
                        text: "/ " + theme.total
                        color: htpc.mutedColor
                        font.pixelSize: 22 * theme.u
                    }
                }

                Rectangle {
                    anchors.right: parent.right
                    width: 180 * theme.u
                    height: 4 * theme.u
                    radius: height / 2
                    color: Qt.rgba(1, 1, 1, 0.12)

                    Rectangle {
                        width: Math.max(parent.height, parent.width * (theme.line(theme.cursor) + 1) / Math.max(1, theme.total))
                        height: parent.height
                        radius: height / 2
                        color: htpc.accentColor
                        Behavior on width { NumberAnimation { duration: 180 } }
                    }
                }
            }
        }

        // No games yet: say so, and where to fix it.
        Column {
            visible: theme.total === 0
            anchors.centerIn: parent
            spacing: 22 * theme.u
            width: Math.min(parent.width - 160 * theme.u, 900 * theme.u)

            Text {
                visible: theme.activeTab === 1
                anchors.horizontalCenter: parent.horizontalCenter
                text: "★"
                color: htpc.accentColor
                font.pixelSize: 120 * theme.u
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: theme.activeTab === 1 ? theme.tr("htpc.favorites.empty")
                    : (theme.library ? theme.library.empty : "")
                color: htpc.textColor
                font.pixelSize: 34 * theme.u
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
            }
            PromptHint {
                anchors.horizontalCenter: parent.horizontalCenter
                buttons: theme.activeTab === 1 ? ["west"] : ["select"]
                text: theme.activeTab === 1 ? theme.tr("htpc.favorites.how") : theme.tr("htpc.prompt.settings")
                color: htpc.mutedColor
                size: 34 * theme.u
                onClicked: if (theme.activeTab === 0 && theme.host) theme.host.openSettings()
            }
        }
    }

    // -------------------------------------------------------------------------
    // Footer: what the buttons do, with the pad's own buttons
    // -------------------------------------------------------------------------
    Item {
        x: 56 * theme.u
        width: parent.width - 112 * theme.u
        y: parent.height - 36 * theme.u - height
        height: 40 * theme.u

        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: 40 * theme.u

            PromptHint {
                visible: theme.total > 0
                buttons: ["south"]
                text: theme.tr("htpc.prompt.play")
                strong: true
                size: 36 * theme.u
                onClicked: theme.launch()
            }
            PromptHint {
                visible: theme.total > 0
                buttons: ["north"]
                text: theme.tr("htpc.prompt.details")
                size: 36 * theme.u
                onClicked: theme.handleCommand(7)
            }
            PromptHint {
                visible: theme.total > 0
                buttons: ["west"]
                text: theme.currentGame.favorite ? theme.tr("htpc.prompt.unfavorite") : theme.tr("htpc.prompt.favorite")
                size: 36 * theme.u
                onClicked: theme.toggleFavorite()
            }
            PromptHint {
                buttons: ["select"]
                text: theme.tr("htpc.prompt.settings")
                size: 36 * theme.u
                onClicked: if (theme.host) theme.host.openSettings()
            }
            PromptHint {
                buttons: ["start"]
                text: theme.tr("htpc.prompt.controller")
                size: 36 * theme.u
                onClicked: if (theme.host) theme.host.openControllerPanel()
            }
        }

        PromptHint {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            buttons: htpc.quickButtons
            text: theme.tr("htpc.prompt.quick_menu")
            color: htpc.mutedColor
            size: 30 * theme.u
        }
    }

    // Starting a game: the screen fades out under the cover coming forward.
    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: theme.launching ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 380; easing.type: Easing.InQuad } }
    }

    // The Z-Wheel's opening, played once when the theme comes up, on the palette's background.
    Rectangle {
        id: opening
        anchors.fill: parent
        color: htpc.bgColor
        visible: theme.zwheelOpening !== "" && !done
        property bool done: false

        function finish() {
            done = true
        }

        AnimatedImage {
            anchors.fill: parent
            source: theme.zwheelOpening
            fillMode: Image.PreserveAspectFit
            playing: opening.visible
            // GIFs loop on their own; the opening is shown once.
            onCurrentFrameChanged: {
                if (frameCount > 0 && currentFrame === frameCount - 1)
                    opening.finish()
            }
            onStatusChanged: {
                if (status === AnimatedImage.Error)
                    opening.finish()
            }
        }
    }
}
