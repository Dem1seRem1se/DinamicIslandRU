import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

ApplicationWindow {
    id: win
    width: 1220; height: 760; minimumWidth: 980; minimumHeight: 640
    visible: true; title: "Dynamic Island RU 0.1.0 Beta Fixed 5 · Qt Quick"
    color: "#0b0e14"
    onClosing: function(close) { close.accepted = true; backend.exitApplication() }
    onVisibilityChanged: {
        if (visibility === Window.Minimized && backend.trayEnabled) {
            Qt.callLater(backend.hideToTray)
        }
    }
    property color accent: backend.accentColor
    readonly property var pageOrder: ["Главная", "Задачи", "Заметки", "Фокус", "Музыка", "Календарь", "Система", "Настройки"]
    readonly property var pageSections: [pageHome, pageTasks, pageNotes, pageFocus, pageMusic, pageCalendar, pageSystem, pageSettings]
    property bool syncingPageFromScroll: false

    function updateActivePage() {
        const marker = pageScroll.contentY + Math.min(120, pageScroll.height * 0.35)
        let activeIndex = 0
        for (let i = 0; i < pageSections.length; ++i) {
            if (pageScroll.contentY + 2 >= pageSections[i].y)
                activeIndex = i
        }
        if (backend.page !== pageOrder[activeIndex]) {
            syncingPageFromScroll = true
            backend.navigate(pageOrder[activeIndex])
            syncingPageFromScroll = false
        }
    }

    function scrollToPage(index) {
        if (index < 0 || index >= pageSections.length)
            return
        pageScrollAnimation.stop()
        pageScrollAnimation.to = Math.max(0, Math.min(pageSections[index].y, pageScroll.contentHeight - pageScroll.height))
        pageScrollAnimation.start()
    }

    Rectangle { anchors.fill: parent; color: "#0b0e14" }
    Image { anchors.fill: parent; source: backend.mainBackground; fillMode: Image.PreserveAspectCrop; opacity: backend.mainBackground !== "" ? 0.24 : 0; cache: false }
    ColumnLayout {
        anchors.fill: parent; anchors.margins: 24; spacing: 18
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout { spacing: 2
                Label { text: "DYNAMIC ISLAND"; color: "#8290a5"; font.pixelSize: 11; font.bold: true }
                Label { text: "Добро пожаловать"; color: "#f3f6fc"; font.pixelSize: 25; font.bold: true }
                Label { text: "Рабочее пространство"; color: "#9aa8bb"; font.pixelSize: 13 }
            }
            Item { Layout.fillWidth: true }
            Label { text: Qt.formatDateTime(new Date(), "ddd, dd MMMM yyyy · hh:mm"); color: "#9aa8bb"; font.pixelSize: 13 }
            Rectangle { width: 9; height: 9; radius: 5; color: "#54d6a0" }
        }
        RowLayout {
            Layout.fillWidth: true; Layout.fillHeight: true; spacing: 16
            Rectangle {
                Layout.preferredWidth: 188; Layout.fillHeight: true; radius: 20; color: "#141a24"; border.color: "#222c3b"
                ColumnLayout { anchors.fill: parent; anchors.margins: 12; spacing: 7
                    Repeater { model: ["Главная", "Задачи", "Заметки", "Фокус", "Музыка", "Календарь", "Система", "Настройки"]
                        delegate: Button {
                            Layout.fillWidth: true; Layout.preferredHeight: 44
                            text: modelData
                            highlighted: backend.page === modelData
                            onClicked: backend.navigate(modelData)
                            background: Rectangle { radius: 12; color: backend.page === modelData ? Qt.darker(win.accent, 2.2) : "transparent" }
                            contentItem: Text { text: parent.text; color: backend.page === modelData ? "#ffffff" : "#9aa8bb"; font.pixelSize: 14; font.bold: backend.page === modelData; verticalAlignment: Text.AlignVCenter; leftPadding: 13 }
                        }
                    }
                    Item { Layout.fillHeight: true }
                    Label { text: "Версия 0.1.0 Beta Fixed 5 · Qt"; color: "#627087"; font.pixelSize: 11 }
                }
            }
            Item {
                Layout.fillWidth: true; Layout.fillHeight: true
                ColumnLayout {
                    anchors.fill: parent; spacing: 16
                    RowLayout {
                        Layout.fillWidth: true; Layout.preferredHeight: 188; spacing: 16
                        Rectangle {
                            Layout.fillWidth: true; Layout.fillHeight: true; radius: 20; color: "#1c2633"; border.color: "#35485e"
                            ColumnLayout { anchors.fill: parent; anchors.margins: 20; spacing: 9
                                Label { text: "РАБОЧАЯ СЕССИЯ"; color: "#91a7c0"; font.pixelSize: 11; font.bold: true }
                                Label { text: backend.workTime; color: "#ffffff"; font.pixelSize: 34; font.bold: true }
                                RowLayout { spacing: 8
                                    Button { text: backend.workRunning ? "Пауза" : "Начать"; onClicked: backend.toggleWork() }
                                    Button { text: "Сброс"; onClicked: backend.resetWork() }
                                }
                            }
                        }
                        Rectangle {
                            Layout.fillWidth: true; Layout.fillHeight: true; radius: 20; color: "#202338"; border.color: "#414567"
                            ColumnLayout { anchors.fill: parent; anchors.margins: 20; spacing: 9
                                Label { text: "ФОКУС / POMODORO"; color: "#aaaed0"; font.pixelSize: 11; font.bold: true }
                                Label { text: backend.focusTime; color: "#ffffff"; font.pixelSize: 34; font.bold: true }
                                RowLayout { spacing: 8
                                    Button { text: backend.focusRunning ? "Пауза" : "Старт"; onClicked: backend.toggleFocus() }
                                    Button { text: "Сброс"; onClicked: backend.resetFocus() }
                                }
                            }
                        }
                    }
                    Rectangle {
                        Layout.fillWidth: true; Layout.fillHeight: true; radius: 20; color: "#141a24"; border.color: "#222c3b"
                        Flickable {
                            id: pageScroll
                            anchors.fill: parent
                            anchors.margins: 22
                            clip: true
                            contentWidth: width
                            contentHeight: pageColumn.height
                            boundsBehavior: Flickable.StopAtBounds
                            flickDeceleration: 2200
                            onContentYChanged: win.updateActivePage()
                            ScrollBar.vertical: ScrollBar {
                                policy: ScrollBar.AsNeeded
                            }

                            Column {
                                id: pageColumn
                                width: pageScroll.width
                                spacing: 22
                                height: (pageScroll.height * 7) + pageSettings.height + (spacing * 7)
                            Item { id: pageHome; width: pageColumn.width; height: pageScroll.height; ColumnLayout { anchors.fill: parent; spacing: 12
                                Label { text: "Обзор"; color: "#f3f6fc"; font.pixelSize: 23; font.bold: true }
                                Label { text: "Быстрый доступ к основным разделам и инструментам приложения."; color: "#9aa8bb"; wrapMode: Text.WordWrap }
                                Rectangle { Layout.fillWidth: true; height: 1; color: "#283344" }
                                Label { text: "Быстрые действия"; color: "#e4eaf3"; font.pixelSize: 15; font.bold: true }
                                RowLayout { spacing: 10
                                    Button { text: "Открыть задачи"; onClicked: backend.navigate("Задачи") }
                                    Button { text: "Открыть заметки"; onClicked: backend.navigate("Заметки") }
                                    Button { text: "Настроить фон"; onClicked: backend.setBackground("main") }
                                }
                                Item { Layout.fillHeight: true }
                                Label { text: "Медиасессии Windows, системный трей и глобальные горячие клавиши уже подключены в этом этапе."; color: "#71829a"; wrapMode: Text.WordWrap }
                            } }
                            Item { id: pageTasks; width: pageColumn.width; height: pageScroll.height; ColumnLayout { anchors.fill: parent; spacing: 12
                                Label { text: "Задачи · " + backend.taskCount; color: "#f3f6fc"; font.pixelSize: 22; font.bold: true }
                                RowLayout { Layout.fillWidth: true
                                    TextField { id: taskInput; Layout.fillWidth: true; placeholderText: "Новая задача…"; onAccepted: { backend.addTask(text); text = "" } }
                                    Button { text: "Добавить"; onClicked: { backend.addTask(taskInput.text); taskInput.text = "" } }
                                }
                                ListView { Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 6; model: backend.tasks
                                    delegate: Rectangle { width: ListView.view.width; height: 48; radius: 10; color: "#1c2532"
                                        RowLayout { anchors.fill: parent; anchors.leftMargin: 10; anchors.rightMargin: 10
                                            CheckBox { checked: modelData.done; onToggled: backend.setTaskDone(index, checked) }
                                            Label { Layout.fillWidth: true; text: modelData.text; color: modelData.done ? "#71829a" : "#e8edf5"; font.strikeout: modelData.done; elide: Text.ElideRight }
                                            Button { text: "Удалить"; onClicked: backend.deleteTask(index) }
                                        }
                                    }
                                }
                            } }
                            Item { id: pageNotes; width: pageColumn.width; height: pageScroll.height; ColumnLayout { anchors.fill: parent; spacing: 12
                                Label { text: "Заметки"; color: "#f3f6fc"; font.pixelSize: 22; font.bold: true }
                                TextArea {
                                    id: notesArea
                                    Layout.fillWidth: true; Layout.fillHeight: true
                                    text: backend.notes; placeholderText: "Ваши заметки…"; color: "#e8edf5"
                                    background: Rectangle { color: "#1c2532"; radius: 12 }
                                    onTextChanged: notesSave.restart()
                                }
                                Timer { id: notesSave; interval: 500; onTriggered: backend.saveNotes(notesArea.text) }
                            } }
                            Item { id: pageFocus; width: pageColumn.width; height: pageScroll.height; ColumnLayout { anchors.fill: parent; spacing: 12
                                Label { text: "Фокус"; color: "#f3f6fc"; font.pixelSize: 22; font.bold: true }
                                Label { text: "Длительность сессии (минуты)"; color: "#9aa8bb" }
                                SpinBox { from: 1; to: 180; value: 25; onValueModified: backend.setFocusMinutes(value) }
                                Label { text: "Таймер сохраняет выбранную длительность в общих настройках."; color: "#71829a" }
                            } }
                            Item { id: pageMusic; width: pageColumn.width; height: pageScroll.height; ColumnLayout { anchors.fill: parent; spacing: 12
                                Label { text: "Музыка"; color: "#f3f6fc"; font.pixelSize: 22; font.bold: true }
                                Rectangle { Layout.fillWidth: true; radius: 14; color: "#1c2532"; border.color: "#2c3a4d"; implicitHeight: 112
                                    ColumnLayout { anchors.fill: parent; anchors.margins: 16; spacing: 5
                                        Label { text: backend.trackTitle; color: "#f3f6fc"; font.pixelSize: 17; font.bold: true; elide: Text.ElideRight; Layout.fillWidth: true }
                                        Label { text: (backend.trackArtist || "Исполнитель не указан") + (backend.trackApp ? " · " + backend.trackApp : ""); color: "#9aa8bb"; elide: Text.ElideRight; Layout.fillWidth: true }
                                        Label { text: backend.trackPlaying ? "Сейчас воспроизводится" : "На паузе / ожидание"; color: backend.trackPlaying ? "#56d69e" : "#71829a"; font.pixelSize: 11 }
                                    }
                                }
                                RowLayout {
                                    Button { text: "⏮ Предыдущий"; onClicked: backend.previousTrack() }
                                    Button { text: backend.trackPlaying ? "⏸ Пауза" : "▶ Воспроизвести"; onClicked: backend.togglePlayback() }
                                    Button { text: "Следующий ⏭"; onClicked: backend.nextTrack() }
                                }
                                Label { text: "Доступные медиасеансы Windows"; color: "#dce5f2"; font.bold: true }
                                ListView { Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 5; model: backend.mediaSessions
                                    delegate: Rectangle { width: ListView.view.width; height: 44; radius: 9; color: modelData.id === backend.trackApp ? "#263b58" : "#1c2532"
                                        RowLayout { anchors.fill: parent; anchors.leftMargin: 12; anchors.rightMargin: 10
                                            Label { Layout.fillWidth: true; text: modelData.title + (modelData.artist ? " — " + modelData.artist : ""); color: "#dce5f2"; elide: Text.ElideRight }
                                            Label { text: modelData.playing ? "●" : "○"; color: modelData.playing ? "#56d69e" : "#71829a" }
                                            Button { text: "Выбрать"; onClicked: backend.selectMediaSession(modelData.id) }
                                        }
                                    }
                                }
                                Label { text: "Приоритет выбора: Яндекс Музыка, затем активный проигрыватель. При отсутствии WinRT используются системные медиаклавиши."; color: "#71829a"; wrapMode: Text.WordWrap; font.pixelSize: 11 }
                            } }
                            Item { id: pageCalendar; width: pageColumn.width; height: pageScroll.height; Label { anchors.centerIn: parent; text: "Календарь — переносируется следующим этапом"; color: "#9aa8bb" } }
                            Item { id: pageSystem; width: pageColumn.width; height: pageScroll.height; ColumnLayout { anchors.fill: parent; spacing: 16
                                Label { text: "Состояние системы"; color: "#f3f6fc"; font.pixelSize: 22; font.bold: true }
                                GridLayout { columns: 2; columnSpacing: 14; rowSpacing: 14; Layout.fillWidth: true
                                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 116; radius: 14; color: "#1c2532"
                                        Column { anchors.fill: parent; anchors.margins: 14; spacing: 7
                                            Label { text: "ПРОЦЕССОР"; color: "#9aa8bb"; font.pixelSize: 11 }
                                            Label { text: Math.round(backend.cpuPercent) + "%"; color: "#ffffff"; font.pixelSize: 29; font.bold: true }
                                            Rectangle { width: parent.width; height: 7; radius: 4; color: "#303c4d"; Rectangle { width: parent.width*backend.cpuPercent/100; height: parent.height; radius: 4; color: "#4d9cff" } }
                                        }
                                    }
                                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 116; radius: 14; color: "#1c2532"
                                        Column { anchors.fill: parent; anchors.margins: 14; spacing: 7
                                            Label { text: "ОПЕРАТИВНАЯ ПАМЯТЬ"; color: "#9aa8bb"; font.pixelSize: 11 }
                                            Label { text: Math.round(backend.ramPercent) + "%"; color: "#ffffff"; font.pixelSize: 29; font.bold: true }
                                            Label { text: backend.ramText; color: "#9aa8bb"; font.pixelSize: 11 }
                                            Rectangle { width: parent.width; height: 7; radius: 4; color: "#303c4d"; Rectangle { width: parent.width*backend.ramPercent/100; height: parent.height; radius: 4; color: "#56d69e" } }
                                        }
                                    }
                                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 116; radius: 14; color: "#1c2532"
                                        Column { anchors.fill: parent; anchors.margins: 14; spacing: 7
                                            Label { text: "ГРАФИЧЕСКИЙ ПРОЦЕССОР"; color: "#9aa8bb"; font.pixelSize: 11 }
                                            Label { text: backend.gpuPercent >= 0 ? backend.gpuPercent + "%" : "—"; color: "#ffffff"; font.pixelSize: 29; font.bold: true }
                                            Label { text: backend.gpuName + (backend.gpuTemp >= 0 ? " · " + backend.gpuTemp + " °C" : ""); color: "#9aa8bb"; font.pixelSize: 11; elide: Text.ElideRight }
                                        }
                                    }
                                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 116; radius: 14; color: "#1c2532"
                                        Column { anchors.fill: parent; anchors.margins: 14; spacing: 9
                                            Label { text: "ПОЛНОЭКРАННЫЙ РЕЖИМ"; color: "#9aa8bb"; font.pixelSize: 11 }
                                            Label { text: backend.fullscreenActive ? "Обнаружено полноэкранное окно" : "Полноэкранное окно не обнаружено"; color: backend.fullscreenActive ? "#f0bd64" : "#56d69e"; wrapMode: Text.WordWrap }
                                            Label { text: "Проверка активного окна Windows"; color: "#71829a"; font.pixelSize: 11 }
                                        }
                                    }
                                }
                                Label { text: "CPU и RAM обновляются автоматически. GPU определяется через NVIDIA nvidia-smi; для AMD/Intel потребуется отдельный источник датчиков."; color: "#71829a"; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                            } }
                            Item { id: pageSettings; width: pageColumn.width; height: 1400; ColumnLayout { anchors.fill: parent; spacing: 12
                                Label { text: "Персональное оформление"; color: "#f3f6fc"; font.pixelSize: 22; font.bold: true }
                                Label { text: "Выберите отдельный фон главного окна и будущего динамического острова. Поддерживаются изображения и GIF."; color: "#9aa8bb"; wrapMode: Text.WordWrap }
                                RowLayout {
                                    Button { text: "Фон приложения"; onClicked: backend.setBackground("main") }
                                    Button { text: "Фон острова"; onClicked: backend.setBackground("island") }
                                }
                                Label { text: "Фоны записываются в %APPDATA%/DynamicIslandRU/data.json"; color: "#71829a" }
                                RowLayout {
                                    Button { text: "Убрать фон приложения"; onClicked: backend.clearBackground("main") }
                                    Button { text: "Убрать фон острова"; onClicked: backend.clearBackground("island") }
                                }
                                Rectangle { Layout.fillWidth: true; height: 1; color: "#283344" }
                                Label { text: "Цветовая схема"; color: "#f3f6fc"; font.pixelSize: 17; font.bold: true }
                                RowLayout {
                                    Label { text: "Текущий акцент"; color: "#9aa8bb" }
                                    Rectangle { width: 26; height: 26; radius: 13; color: backend.accentColor; border.color: "#ffffff" }
                                    Label { text: backend.accentColor; color: "#dce5f2" }
                                    Button { text: "Выбрать цвет"; onClicked: backend.chooseAccentColor() }
                                }
                                CheckBox { text: "Автоматически подбирать акцент под фон"; checked: backend.autoAccent; onToggled: backend.setAutoAccent(checked) }
                                RowLayout {
                                    Button { text: "Синий"; onClicked: backend.setAccentColor("#4d9cff") }
                                    Button { text: "Фиолетовый"; onClicked: backend.setAccentColor("#a78bfa") }
                                    Button { text: "Зелёный"; onClicked: backend.setAccentColor("#39c98a") }
                                    Button { text: "Розовый"; onClicked: backend.setAccentColor("#f472b6") }
                                }
                                Rectangle { Layout.fillWidth: true; height: 1; color: "#283344" }
                                Label { text: "Настройка динамического острова"; color: "#f3f6fc"; font.pixelSize: 17; font.bold: true }
                                Label { text: "Ширина: " + backend.islandWidth + " px"; color: "#9aa8bb" }
                                Slider { id: islandWidthSlider; Layout.fillWidth: true; from: 340; to: 720; stepSize: 10; value: backend.islandWidth; onPressedChanged: if (!pressed) backend.setIslandSize(Math.round(value), backend.islandHeight) }
                                Label { text: "Высота: " + backend.islandHeight + " px"; color: "#9aa8bb" }
                                Slider { id: islandHeightSlider; Layout.fillWidth: true; from: 56; to: 160; stepSize: 2; value: backend.islandHeight; onPressedChanged: if (!pressed) backend.setIslandSize(backend.islandWidth, Math.round(value)) }
                                Label { text: "Отступ сверху: " + backend.islandTop + " px"; color: "#9aa8bb" }
                                Slider { Layout.fillWidth: true; from: 0; to: 160; stepSize: 2; value: backend.islandTop; onPressedChanged: if (!pressed) backend.setIslandTop(Math.round(value)) }
                                Label { text: "Прозрачность: " + Math.round(backend.islandOpacity * 100) + "%"; color: "#9aa8bb" }
                                Slider { Layout.fillWidth: true; from: 0.35; to: 1.0; stepSize: 0.05; value: backend.islandOpacity; onPressedChanged: if (!pressed) backend.setIslandOpacity(value) }
                                CheckBox { text: "Плавные анимации острова"; checked: backend.animationsEnabled; onToggled: backend.setAnimationsEnabled(checked) }
                                Button { text: "Сбросить персональное оформление"; onClicked: backend.resetDesign() }
                                Rectangle { Layout.fillWidth: true; height: 1; color: "#283344" }
                                Label { text: "Поведение приложения"; color: "#f3f6fc"; font.pixelSize: 17; font.bold: true }
                                CheckBox { text: "Сворачивать в системный трей при сворачивании окна"; checked: backend.trayEnabled; onToggled: backend.setTrayEnabled(checked) }
                                CheckBox { text: "Глобальные клавиши управления музыкой"; checked: backend.hotkeysEnabled; onToggled: backend.setHotkeysEnabled(checked) }
                                CheckBox { text: "Скрывать остров поверх полноэкранных игр и приложений"; checked: backend.hideFullscreen; onToggled: backend.setHideFullscreen(checked) }
                                Label { text: "Горячие клавиши: Ctrl + Alt + ← / Space / →"; color: "#71829a" }
                            } }
                            }
                        }
                    }
                }
            }
        }
        Label { Layout.fillWidth: true; text: "Данные: %APPDATA%/DynamicIslandRU/data.json     ·     " + backend.page; color: "#66758b"; font.pixelSize: 11 }
    }
    NumberAnimation {
        id: pageScrollAnimation
        target: pageScroll
        property: "contentY"
        duration: 380
        easing.type: Easing.OutCubic
    }
    Component.onCompleted: Qt.callLater(function() {
        const initialIndex = win.pageOrder.indexOf(backend.page)
        if (initialIndex >= 0)
            pageScroll.contentY = win.pageSections[initialIndex].y
    })
    Connections {
        target: backend
        function onPageChanged() {
            const nextIndex = win.pageOrder.indexOf(backend.page)
            if (!win.syncingPageFromScroll && nextIndex >= 0) {
                pageScrollAnimation.stop()
                win.scrollToPage(nextIndex)
            }
        }
    }
    Window {
        id: island
        width: backend.islandWidth + (backend.islandExpanded ? 130 : 0)
        height: backend.islandHeight + (backend.islandExpanded ? 48 : 0)
        x: (Screen.width-width)/2; y: backend.islandTop
        opacity: backend.islandOpacity
        visible: backend.islandVisible; flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: "transparent"; title: "Dynamic Island RU"
        Behavior on width { NumberAnimation { duration: backend.animationsEnabled ? 260 : 0; easing.type: Easing.OutCubic } }
        Behavior on height { NumberAnimation { duration: backend.animationsEnabled ? 220 : 0 } }
        Behavior on opacity { NumberAnimation { duration: backend.animationsEnabled ? 180 : 0 } }
        Rectangle { anchors.fill: parent; radius: Math.min(30, height/2); color: "#090c12"; border.color: win.accent; border.width: 1; clip: true
            Image { anchors.fill: parent; source: backend.islandBackground; fillMode: Image.PreserveAspectCrop; opacity: backend.islandBackground !== "" ? 0.35 : 0 }
            TapHandler { acceptedButtons: Qt.LeftButton; onDoubleTapped: backend.toggleIslandExpanded() }
            RowLayout { z: 1; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; height: backend.islandHeight; anchors.leftMargin: 18; anchors.rightMargin: 16; spacing: 8
                Rectangle { width: 8; height: 8; radius: 4; color: win.accent }
                Label { text: "DYNAMIC ISLAND"; color: "#dce5f2"; font.pixelSize: 11; font.bold: true }
                Item { Layout.fillWidth: true }
                Label { text: backend.workTime; color: "#91a6c1"; font.pixelSize: 12; font.bold: true }
                Rectangle { width: 1; height: 24; color: "#344154" }
                Label { Layout.maximumWidth: 130; text: backend.trackTitle; color: "#dce5f2"; font.pixelSize: 11; elide: Text.ElideRight }
                Button { text: "⏮"; onClicked: backend.previousTrack() }
                Button { text: backend.trackPlaying ? "⏸" : "▶"; onClicked: backend.togglePlayback() }
                Button { text: "⏭"; onClicked: backend.nextTrack() }
                Button { text: backend.islandExpanded ? "−" : "+"; onClicked: backend.toggleIslandExpanded() }
            }
            Label { anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.leftMargin: 20; anchors.rightMargin: 20; anchors.bottomMargin: 9; visible: backend.islandExpanded; text: (backend.trackArtist || "Исполнитель не указан") + "   ·   Двойной щелчок по острову — свернуть/развернуть"; color: "#91a6c1"; font.pixelSize: 11; elide: Text.ElideRight }
        }
    }
}
