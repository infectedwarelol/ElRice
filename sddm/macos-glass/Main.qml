import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Effects

Rectangle {
    id: root
    width: 1920
    height: 1080
    color: "#14127a"

    readonly property string textFont: "Inter"
    readonly property color glassFill: Qt.rgba(0.42, 0.47, 0.95, 0.22)
    readonly property color glassHover: Qt.rgba(0.52, 0.57, 1, 0.34)
    readonly property color cardFill: Qt.rgba(0.10, 0.12, 0.45, 1)
    readonly property color cardBorder: Qt.rgba(0.70, 0.74, 1, 0.22)
    readonly property string pendingFile: "file:///var/lib/elrice/notifications.json"
    readonly property string iconDirectory: "file:///var/lib/elrice/icons/"
    property var pendingNotifications: []
    property bool notificationsExpanded: false

    function loadPendingNotifications() {
        const request = new XMLHttpRequest()
        request.onreadystatechange = function() {
            if (request.readyState !== XMLHttpRequest.DONE || request.responseText.length === 0)
                return
            try {
                const parsed = JSON.parse(request.responseText)
                if (Array.isArray(parsed))
                    root.pendingNotifications = parsed.filter(entry => entry && typeof entry.app === "string")
            } catch (error) {
                root.pendingNotifications = []
            }
        }
        request.open("GET", pendingFile)
        request.send()
    }

    function relativeTime(seconds) {
        const elapsed = Math.max(0, Math.floor(Date.now() / 1000) - seconds)
        if (elapsed < 60)
            return "now"
        if (elapsed < 3600)
            return Math.floor(elapsed / 60) + "m ago"
        if (elapsed < 86400)
            return Math.floor(elapsed / 3600) + "h ago"
        return Math.floor(elapsed / 86400) + "d ago"
    }

    readonly property int summaryAppLimit: 3

    function remainingApps() {
        const apps = []
        const seen = {}
        for (const entry of pendingNotifications.slice(1)) {
            if (seen[entry.app])
                continue
            seen[entry.app] = true
            apps.push({ app: entry.app, icon: typeof entry.icon === "string" ? entry.icon : "" })
        }
        return apps
    }

    function remainingSummary() {
        const apps = remainingApps()
        const names = apps.slice(0, summaryAppLimit).map(entry => entry.app)
        const overflow = apps.length > summaryAppLimit ? ", ..." : ""
        return "+" + (pendingNotifications.length - 1) + " from " + names.join(", ") + overflow
    }

    Component.onCompleted: loadPendingNotifications()
    property string fallbackUserName: ""
    readonly property string userName: userModel.lastUser !== "" ? userModel.lastUser : fallbackUserName
    property var sessionNames: []
    property int sessionIndex: sessionModel.lastIndex >= 0 ? sessionModel.lastIndex : 0
    property bool loginFailed: false

    function attemptLogin() {
        if (passwordField.text.length === 0 || userName === "")
            return
        loginFailed = false
        sddm.login(userName, passwordField.text, sessionIndex)
    }

    Repeater {
        model: userModel
        delegate: Item {
            Component.onCompleted: {
                if (index === 0 && root.fallbackUserName === "")
                    root.fallbackUserName = model.name
            }
        }
    }

    Repeater {
        model: sessionModel
        delegate: Item {
            Component.onCompleted: {
                const names = root.sessionNames.slice()
                names[index] = model.name
                root.sessionNames = names
            }
        }
    }

    Connections {
        target: sddm
        function onLoginFailed() {
            root.loginFailed = true
            passwordField.text = ""
            passwordField.forceActiveFocus()
            shake.restart()
        }
    }

    Image {
        id: wallpaper
        anchors.fill: parent
        source: config.background
        fillMode: Image.PreserveAspectCrop
        asynchronous: false
        visible: false
    }

    MultiEffect {
        anchors.fill: parent
        source: wallpaper
        blurEnabled: true
        blurMax: 64
        blur: 1.0
        brightness: -0.05
        saturation: 0.1
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(0.05, 0.06, 0.35, 0.22)
    }

    Timer {
        interval: 1000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            const now = new Date()
            dateLabel.text = Qt.formatDate(now, "dddd, d MMMM")
            timeLabel.text = Qt.formatTime(now, "HH:mm")
        }
    }

    Column {
        id: clockColumn
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        anchors.topMargin: root.height * 0.08
        spacing: 0

        Text {
            id: dateLabel
            anchors.horizontalCenter: parent.horizontalCenter
            color: "white"
            font.family: root.textFont
            font.pixelSize: 24
            font.weight: Font.DemiBold
        }

        Text {
            id: timeLabel
            anchors.horizontalCenter: parent.horizontalCenter
            color: "white"
            font.family: root.textFont
            font.pixelSize: 120
            font.weight: Font.Bold
        }
    }

    component NotificationCard: Rectangle {
        property string application: ""
        property string timeText: ""
        property string iconName: ""
        width: 420
        height: 72
        radius: 22
        color: root.cardFill
        border.width: 1
        border.color: root.cardBorder

        Rectangle {
            id: badge
            anchors.left: parent.left
            anchors.leftMargin: 14
            anchors.verticalCenter: parent.verticalCenter
            width: 44
            height: 44
            radius: 11
            color: appIcon.status === Image.Ready ? "transparent" : root.glassFill
            border.width: appIcon.status === Image.Ready ? 0 : 1
            border.color: root.cardBorder

            Image {
                id: appIcon
                anchors.fill: parent
                source: parent.parent.iconName.length > 0 ? root.iconDirectory + parent.parent.iconName : ""
                sourceSize.width: 88
                sourceSize.height: 88
                fillMode: Image.PreserveAspectFit
                smooth: true
                asynchronous: true
            }

            Text {
                anchors.centerIn: parent
                visible: appIcon.status !== Image.Ready
                text: parent.parent.application.length > 0 ? parent.parent.application.charAt(0).toUpperCase() : "?"
                color: "white"
                font.family: root.textFont
                font.pixelSize: 20
                font.weight: Font.Bold
            }
        }

        Column {
            anchors.left: badge.right
            anchors.leftMargin: 12
            anchors.right: timeLabelCard.left
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2

            Text {
                width: parent.width
                text: parent.parent.application
                elide: Text.ElideRight
                color: "white"
                font.family: root.textFont
                font.pixelSize: 15
                font.weight: Font.Bold
            }

            Text {
                text: "Notification"
                color: Qt.rgba(1, 1, 1, 0.85)
                font.family: root.textFont
                font.pixelSize: 14
            }
        }

        Text {
            id: timeLabelCard
            anchors.right: parent.right
            anchors.rightMargin: 16
            anchors.top: parent.top
            anchors.topMargin: 14
            text: parent.timeText
            color: Qt.rgba(1, 1, 1, 0.6)
            font.family: root.textFont
            font.pixelSize: 12
        }
    }

    Item {
        id: notificationArea
        visible: root.pendingNotifications.length > 0
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: clockColumn.bottom
        anchors.topMargin: 28
        anchors.bottom: loginColumn.top
        anchors.bottomMargin: 24
        width: 420
        clip: true

        Item {
            id: collapsedStack
            visible: !root.notificationsExpanded
            width: parent.width
            height: 72 + (root.pendingNotifications.length > 1 ? 48 : 0) + (root.pendingNotifications.length > 2 ? 10 : 0)

            Rectangle {
                visible: root.pendingNotifications.length > 2
                x: 32
                y: 72 + 4
                width: parent.width - 64
                height: 54
                radius: 18
                color: Qt.rgba(0.08, 0.10, 0.38, 1)
                border.width: 1
                border.color: root.cardBorder
            }

            Rectangle {
                visible: root.pendingNotifications.length > 1
                x: 16
                y: 72 - 18
                width: parent.width - 32
                height: 62
                radius: 20
                color: root.cardFill
                border.width: 1
                border.color: root.cardBorder

                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.verticalCenter: parent.bottom
                    anchors.verticalCenterOffset: -(parent.y + parent.height - 72) / 2
                    spacing: 10

                    Row {
                        id: summaryIcons
                        readonly property var apps: root.pendingNotifications.length > 1 ? root.remainingApps().slice(0, root.summaryAppLimit) : []
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: apps.length > 2 ? -9 : 6

                        Repeater {
                            model: summaryIcons.apps

                            delegate: Rectangle {
                                required property var modelData
                                required property int index
                                z: summaryIcons.apps.length - index
                                width: 24
                                height: 24
                                radius: 8
                                color: Qt.rgba(0.08, 0.10, 0.38, 1)
                                border.width: 2
                                border.color: Qt.rgba(0.10, 0.12, 0.45, 1)

                                Image {
                                    id: summaryIcon
                                    anchors.fill: parent
                                    anchors.margins: 2
                                    source: modelData.icon.length > 0 ? root.iconDirectory + modelData.icon : ""
                                    sourceSize.width: 40
                                    sourceSize.height: 40
                                    fillMode: Image.PreserveAspectFit
                                    smooth: true
                                    asynchronous: true
                                }

                                Text {
                                    anchors.centerIn: parent
                                    visible: summaryIcon.status !== Image.Ready
                                    text: modelData.app.length > 0 ? modelData.app.charAt(0).toUpperCase() : "?"
                                    color: "white"
                                    font.family: root.textFont
                                    font.pixelSize: 10
                                    font.weight: Font.Bold
                                }
                            }
                        }
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, 290)
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                        text: root.pendingNotifications.length > 1 ? root.remainingSummary() : ""
                        color: "white"
                        font.family: root.textFont
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                    }
                }
            }

            NotificationCard {
                application: root.pendingNotifications.length > 0 ? root.pendingNotifications[0].app : ""
                timeText: root.pendingNotifications.length > 0 ? root.relativeTime(root.pendingNotifications[0].time) : ""
                iconName: root.pendingNotifications.length > 0 && typeof root.pendingNotifications[0].icon === "string" ? root.pendingNotifications[0].icon : ""
            }

            MouseArea {
                anchors.fill: parent
                enabled: root.pendingNotifications.length > 1
                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: root.notificationsExpanded = true
            }
        }

        ListView {
            visible: root.notificationsExpanded
            anchors.fill: parent
            spacing: 10
            model: root.pendingNotifications
            boundsBehavior: Flickable.StopAtBounds
            delegate: NotificationCard {
                required property var modelData
                application: modelData.app
                timeText: root.relativeTime(modelData.time)
                iconName: typeof modelData.icon === "string" ? modelData.icon : ""

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.notificationsExpanded = false
                }
            }
        }
    }

    Column {
        id: loginColumn
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.height * 0.12
        spacing: 14

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 96
            height: 96
            radius: 48
            color: root.glassFill
            border.width: 1
            border.color: Qt.rgba(1, 1, 1, 0.25)

            Text {
                anchors.centerIn: parent
                text: root.userName.length > 0 ? root.userName.charAt(0).toUpperCase() : "?"
                color: "white"
                font.family: root.textFont
                font.pixelSize: 42
                font.weight: Font.DemiBold
            }
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: root.userName
            color: "white"
            font.family: root.textFont
            font.pixelSize: 20
            font.weight: Font.DemiBold
        }

        Item {
            id: fieldHolder
            anchors.horizontalCenter: parent.horizontalCenter
            width: 260
            height: 40

            SequentialAnimation {
                id: shake
                NumberAnimation { target: fieldHolder; property: "anchors.horizontalCenterOffset"; to: -12; duration: 50 }
                NumberAnimation { target: fieldHolder; property: "anchors.horizontalCenterOffset"; to: 12; duration: 80 }
                NumberAnimation { target: fieldHolder; property: "anchors.horizontalCenterOffset"; to: -8; duration: 70 }
                NumberAnimation { target: fieldHolder; property: "anchors.horizontalCenterOffset"; to: 0; duration: 60 }
            }

            TextField {
                id: passwordField
                anchors.fill: parent
                echoMode: TextInput.Password
                passwordCharacter: "●"
                placeholderText: "Enter Password"
                placeholderTextColor: Qt.rgba(1, 1, 1, 0.7)
                color: "white"
                font.family: root.textFont
                font.pixelSize: 15
                leftPadding: 18
                rightPadding: 44
                horizontalAlignment: TextInput.AlignLeft
                focus: true
                background: Rectangle {
                    radius: height / 2
                    color: passwordField.activeFocus ? root.glassHover : root.glassFill
                    border.width: 1
                    border.color: root.loginFailed ? Qt.rgba(1, 0.42, 0.38, 0.9) : Qt.rgba(1, 1, 1, 0.25)
                }
                Keys.onReturnPressed: root.attemptLogin()
                Keys.onEnterPressed: root.attemptLogin()
                Component.onCompleted: forceActiveFocus()
            }

            Rectangle {
                anchors.right: parent.right
                anchors.rightMargin: 6
                anchors.verticalCenter: parent.verticalCenter
                width: 28
                height: 28
                radius: 14
                visible: passwordField.text.length > 0
                color: submitArea.containsMouse ? "white" : Qt.rgba(1, 1, 1, 0.85)

                Text {
                    anchors.centerIn: parent
                    text: "→"
                    color: "#1c1c1e"
                    font.pixelSize: 16
                    font.weight: Font.Bold
                }

                MouseArea {
                    id: submitArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.attemptLogin()
                }
            }
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: root.loginFailed ? "Incorrect password" : ""
            color: "white"
            opacity: 0.85
            font.family: root.textFont
            font.pixelSize: 13
            height: 16
        }
    }

    Row {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 32
        spacing: 14

        Rectangle {
            height: 40
            width: sessionText.implicitWidth + 32
            radius: 20
            color: sessionArea.containsMouse ? root.glassHover : root.glassFill
            border.width: 1
            border.color: Qt.rgba(1, 1, 1, 0.25)

            Text {
                id: sessionText
                anchors.centerIn: parent
                text: root.sessionNames[root.sessionIndex] !== undefined ? root.sessionNames[root.sessionIndex] : "Session"
                color: "white"
                font.family: root.textFont
                font.pixelSize: 14
                font.weight: Font.DemiBold
            }

            MouseArea {
                id: sessionArea
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    const count = Math.max(1, sessionModel.rowCount())
                    root.sessionIndex = (root.sessionIndex + 1) % count
                }
            }
        }

        Repeater {
            model: [
                { label: "Sleep", glyph: "☾", visible: sddm.canSuspend, action: function() { sddm.suspend() } },
                { label: "Restart", glyph: "↻", visible: sddm.canReboot, action: function() { sddm.reboot() } },
                { label: "Shut Down", glyph: "⏻", visible: sddm.canPowerOff, action: function() { sddm.powerOff() } }
            ]

            delegate: Rectangle {
                required property var modelData
                visible: modelData.visible
                width: 40
                height: 40
                radius: 20
                color: powerArea.containsMouse ? root.glassHover : root.glassFill
                border.width: 1
                border.color: Qt.rgba(1, 1, 1, 0.25)

                Text {
                    anchors.centerIn: parent
                    text: modelData.glyph
                    color: "white"
                    font.pixelSize: 18
                }

                MouseArea {
                    id: powerArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: modelData.action()
                }
            }
        }
    }
}
