import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import QtQuick.Effects

ApplicationWindow {
    id: win
    width: 1220; height: 760; minimumWidth: 980; minimumHeight: 640
    visible: backend.displayMode === "app"; title: "Dynamic Island RU 0.2.0 · Qt Quick"
    color: "#0b0e14"
    onClosing: function(close) { close.accepted = true; if (notesArea.text !== backend.notes) backend.saveNotes(notesArea.text); backend.exitApplication() }
    onVisibilityChanged: {
        if (visibility === Window.Minimized && backend.trayEnabled) {
            Qt.callLater(backend.hideToTray)
        }
    }
    component IslandButton: Button {
        id: ib
        property color tint: "#4d9cff"
        flat: true; implicitWidth: 34; implicitHeight: 34; padding: 0
        background: Rectangle {
            radius: width / 2
            color: ib.pressed ? Qt.rgba(ib.tint.r, ib.tint.g, ib.tint.b, 0.55) : (ib.hovered ? Qt.rgba(1, 1, 1, 0.24) : Qt.rgba(1, 1, 1, 0.11))
            border.width: 1; border.color: ib.hovered ? Qt.rgba(ib.tint.r, ib.tint.g, ib.tint.b, 0.85) : Qt.rgba(1, 1, 1, 0.18)
        }
        contentItem: Text { text: ib.text; color: "#ffffff"; font.family: "Segoe UI Symbol"; font.pixelSize: 14; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
    }
    component MarqueeText: Item {
        id: mq
        property string text: ""
        property bool marquee: true
        property color color: "#ffffff"
        property int pixelSize: 12
        property bool bold: true
        readonly property bool overflowing: label.implicitWidth > mq.width
        clip: true; implicitHeight: label.implicitHeight
        onTextChanged: { label.x = 0; if (scroll.running) scroll.restart() }
        Text {
            id: label
            text: mq.text; color: mq.color; font.pixelSize: mq.pixelSize; font.bold: mq.bold
            anchors.verticalCenter: parent.verticalCenter
            width: mq.marquee ? implicitWidth : mq.width
            elide: mq.marquee ? Text.ElideNone : Text.ElideRight
            SequentialAnimation on x {
                id: scroll
                running: mq.marquee && mq.overflowing && mq.visible; loops: Animation.Infinite
                onStopped: label.x = 0
                PauseAnimation { duration: backend.animationDuration(1500) }
                NumberAnimation { to: -(label.implicitWidth - mq.width); duration: backend.animationDuration(Math.max(1500, Math.round((label.implicitWidth - mq.width) * 35))) }
                PauseAnimation { duration: backend.animationDuration(1500) }
                NumberAnimation { to: 0; duration: backend.animationDuration(400) }
            }
        }
    }
    property color accent: backend.accentColor
    property date now: new Date()
    Timer { interval: 1000; running: true; repeat: true; onTriggered: win.now = new Date() }
    palette {
        window: "#0b0e14"; windowText: "#e8edf5"
        base: "#1c2532"; text: "#e8edf5"; placeholderText: "#71829a"
        button: "#243044"; buttonText: "#e8edf5"
        highlight: win.accent; highlightedText: "#ffffff"
        mid: "#303c4d"; dark: "#1c2532"; light: "#35485e"
    }
    readonly property var pageOrder: ["Главная", "Задачи", "Заметки", "Фокус", "Музыка", "Календарь", "Система", "Настройки"]

    Rectangle { anchors.fill: parent; color: "#0b0e14" }
    AnimatedImage { anchors.fill: parent; source: backend.mainBackground; fillMode: Image.PreserveAspectCrop; clip: true; smooth: true; opacity: backend.mainBackground !== "" ? 0.24 : 0; cache: false; playing: win.visible }
    ColumnLayout {
        anchors.fill: parent; anchors.margins: 24; spacing: 18
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout { spacing: 2
                Label { text: "DYNAMIC ISLAND"; color: "#8290a5"; font.pixelSize: 11; font.bold: true }
                Label { text: backend.page; color: "#f3f6fc"; font.pixelSize: 25; font.bold: true }
                Label { text: "Рабочее пространство"; color: "#9aa8bb"; font.pixelSize: 13 }
            }
            Item { Layout.fillWidth: true }
            Button { text: "Открыть остров"; onClicked: backend.showIsland() }
            Label { text: Qt.formatDateTime(win.now, "ddd, dd MMMM yyyy · hh:mm"); color: "#9aa8bb"; font.pixelSize: 13 }
            Rectangle { width: 9; height: 9; radius: 5; color: "#54d6a0" }
        }
        RowLayout {
            Layout.fillWidth: true; Layout.fillHeight: true; spacing: 16
            Rectangle {
                Layout.preferredWidth: 188; Layout.fillHeight: true; radius: 20; color: "#141a24"; border.color: "#222c3b"
                ColumnLayout { anchors.fill: parent; anchors.margins: 12; spacing: 7
                    Repeater { model: win.pageOrder
                        delegate: Button {
                            Layout.fillWidth: true; Layout.preferredHeight: 44
                            text: modelData
                            flat: true
                            highlighted: backend.page === modelData
                            onClicked: backend.navigate(modelData)
                            background: Rectangle { radius: 12; color: backend.page === modelData ? Qt.darker(win.accent, 2.2) : (parent.hovered ? "#1c2532" : "transparent"); border.color: backend.page === modelData ? win.accent : "transparent"; border.width: 1 }
                            contentItem: Text { text: parent.text; color: backend.page === modelData ? "#ffffff" : "#9aa8bb"; font.pixelSize: 14; font.bold: backend.page === modelData; verticalAlignment: Text.AlignVCenter; leftPadding: 13 }
                        }
                    }
                    Item { Layout.fillHeight: true }
                    Label { text: "Версия 0.2.0 · Qt"; color: "#627087"; font.pixelSize: 11 }
                }
            }
            Item {
                Layout.fillWidth: true; Layout.fillHeight: true
                ColumnLayout {
                    anchors.fill: parent; spacing: 16
                    Rectangle {
                        Layout.fillWidth: true; Layout.fillHeight: true; radius: 20; color: "#141a24"; border.color: "#222c3b"
                        StackLayout {
                            id: pageStack
                            anchors.fill: parent
                            anchors.margins: 22
                            currentIndex: Math.max(0, win.pageOrder.indexOf(backend.page))
                            Item { id: pageHome; ColumnLayout { anchors.fill: parent; spacing: 12
                                Label { text: "Обзор"; color: "#f3f6fc"; font.pixelSize: 23; font.bold: true }
                                Label { Layout.fillWidth: true; text: "Быстрый доступ к основным разделам и инструментам приложения."; color: "#9aa8bb"; wrapMode: Text.WordWrap }
                                RowLayout { Layout.fillWidth: true; Layout.preferredHeight: 150; spacing: 14
                                    Rectangle { Layout.fillWidth: true; Layout.fillHeight: true; radius: 16; color: "#1c2633"; border.color: "#35485e"
                                        ColumnLayout { anchors.fill: parent; anchors.margins: 16; spacing: 7
                                            Label { text: "РАБОЧАЯ СЕССИЯ"; color: "#91a7c0"; font.pixelSize: 11; font.bold: true }
                                            Label { text: backend.workTime; color: "#ffffff"; font.pixelSize: 32; font.bold: true }
                                            RowLayout { spacing: 8
                                                Button { text: backend.workRunning ? "Пауза" : "Начать"; onClicked: backend.toggleWork() }
                                                Button { text: "Сброс"; onClicked: backend.resetWork() }
                                            }
                                        }
                                    }
                                    Rectangle { Layout.fillWidth: true; Layout.fillHeight: true; radius: 16; color: "#202338"; border.color: "#414567"
                                        ColumnLayout { anchors.fill: parent; anchors.margins: 16; spacing: 7
                                            Label { text: "ФОКУС / POMODORO"; color: "#aaaed0"; font.pixelSize: 11; font.bold: true }
                                            Label { text: backend.focusTime; color: "#ffffff"; font.pixelSize: 32; font.bold: true }
                                            RowLayout { spacing: 8
                                                Button { text: backend.focusRunning ? "Пауза" : "Старт"; onClicked: backend.toggleFocus() }
                                                Button { text: "Сброс"; onClicked: backend.resetFocus() }
                                            }
                                        }
                                    }
                                }
                                Rectangle { Layout.fillWidth: true; height: 1; color: "#283344" }
                                Label { text: "Быстрые действия"; color: "#e4eaf3"; font.pixelSize: 15; font.bold: true }
                                RowLayout { spacing: 10
                                    Button { text: "Открыть задачи"; onClicked: backend.navigate("Задачи") }
                                    Button { text: "Открыть заметки"; onClicked: backend.navigate("Заметки") }
                                    Button { text: "Настроить фон"; onClicked: backend.setBackground("main") }
                                }
                                Item { Layout.fillHeight: true }
                                Label { Layout.fillWidth: true; text: "Медиасессии Windows, системный трей и глобальные горячие клавиши уже подключены в этом этапе."; color: "#71829a"; wrapMode: Text.WordWrap }
                            } }
                            Item { id: pageTasks; ColumnLayout { anchors.fill: parent; spacing: 12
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
                            Item { id: pageNotes; ColumnLayout { anchors.fill: parent; spacing: 12
                                Label { text: "Заметки"; color: "#f3f6fc"; font.pixelSize: 22; font.bold: true }
                                TextArea {
                                    id: notesArea
                                    Layout.fillWidth: true; Layout.fillHeight: true
                                    placeholderText: "Ваши заметки…"; color: "#e8edf5"; wrapMode: TextEdit.Wrap; selectByMouse: true
                                    background: Rectangle { color: "#1c2532"; radius: 12 }
                                    onTextChanged: if (activeFocus) notesSave.restart()
                                    onActiveFocusChanged: if (!activeFocus && text !== backend.notes) backend.saveNotes(text)
                                }
                                Binding { target: notesArea; property: "text"; value: backend.notes; when: !notesArea.activeFocus }
                                Timer { id: notesSave; interval: 500; onTriggered: backend.saveNotes(notesArea.text) }
                            } }
                            Item { id: pageFocus; ColumnLayout { anchors.fill: parent; spacing: 12
                                Label { text: "Фокус"; color: "#f3f6fc"; font.pixelSize: 22; font.bold: true }
                                Label { text: "Длительность сессии (минуты)"; color: "#9aa8bb" }
                                SpinBox { id: focusSpin; from: 1; to: 180; editable: true; value: backend.focusMinutes; onValueModified: backend.setFocusMinutes(value) }
                                Binding { target: focusSpin; property: "value"; value: backend.focusMinutes; when: !focusSpin.activeFocus }
                                Label { text: backend.focusTime; color: "#ffffff"; font.pixelSize: 40; font.bold: true }
                                RowLayout { spacing: 8
                                    Button { text: backend.focusRunning ? "Пауза" : "Старт"; onClicked: backend.toggleFocus() }
                                    Button { text: "Сброс"; onClicked: backend.resetFocus() }
                                }
                                Label { Layout.fillWidth: true; text: "Таймер сохраняет выбранную длительность в общих настройках."; color: "#71829a"; wrapMode: Text.WordWrap }
                                Item { Layout.fillHeight: true }
                            } }
                            Item { id: pageMusic; ColumnLayout { anchors.fill: parent; spacing: 12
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
                                Label { Layout.fillWidth: true; visible: backend.trackSessionId !== ""; text: "Источник: " + backend.trackSessionId + (backend.mediaPreferredId === backend.trackSessionId ? "  ★ приоритетный" : ""); color: "#71829a"; font.pixelSize: 11; elide: Text.ElideMiddle }
                                Label { Layout.fillWidth: true; text: backend.mediaStatus; color: backend.trackApp !== "" ? "#71829a" : "#f0bd64"; wrapMode: Text.WordWrap; font.pixelSize: 11 }
                                RowLayout { Layout.fillWidth: true; spacing: 8
                                    Label { text: "Доступные медиасеансы Windows"; color: "#dce5f2"; font.bold: true; Layout.fillWidth: true }
                                    Button { text: "Обновить"; onClicked: backend.refreshMedia() }
                                    Button { text: "Автовыбор"; enabled: !backend.mediaAutoSelect; onClicked: backend.autoSelectMedia() }
                                    Button { text: "Забыть приоритет"; visible: backend.mediaPreferredId !== ""; onClicked: backend.forgetPreferredMedia() }
                                }
                                ListView { Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 5; model: backend.mediaSessions
                                    delegate: Rectangle { width: ListView.view.width; height: 44; radius: 9; color: modelData.id === backend.trackSessionId ? "#263b58" : "#1c2532"
                                        RowLayout { anchors.fill: parent; anchors.leftMargin: 12; anchors.rightMargin: 10
                                            Label { Layout.fillWidth: true; text: modelData.app + " · " + modelData.title + (modelData.artist ? " — " + modelData.artist : ""); color: "#dce5f2"; elide: Text.ElideRight }
                                            Label { text: modelData.playing ? "●" : "○"; color: modelData.playing ? "#56d69e" : "#71829a" }
                                            Button { text: "Выбрать"; onClicked: backend.selectMediaSession(modelData.id) }
                                            Button { text: modelData.id === backend.mediaPreferredId ? "★" : "Запомнить"; enabled: modelData.id !== backend.mediaPreferredId; onClicked: backend.rememberMediaSession(modelData.id) }
                                        }
                                    }
                                }
                                Label { Layout.fillWidth: true; text: "Приоритет выбора: Яндекс Музыка, затем активный проигрыватель. При отсутствии WinRT используются системные медиаклавиши."; color: "#71829a"; wrapMode: Text.WordWrap; font.pixelSize: 11 }
                            } }
                            Item { id: pageCalendar; Label { anchors.centerIn: parent; text: "Календарь — переносируется следующим этапом"; color: "#9aa8bb" } }
                            Item { id: pageSystem; ColumnLayout { anchors.fill: parent; spacing: 16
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
                            ScrollView { id: pageSettings; clip: true; ColumnLayout { width: pageSettings.availableWidth; spacing: 12
                                Label { text: "Персональное оформление"; color: "#f3f6fc"; font.pixelSize: 22; font.bold: true }
                                Label { Layout.fillWidth: true; text: "Выберите отдельный фон главного окна и будущего динамического острова. Поддерживаются изображения и GIF."; color: "#9aa8bb"; wrapMode: Text.WordWrap }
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
                                Label { text: "Монитор и частота обновления"; color: "#9aa8bb"; font.pixelSize: 12 }
                                ComboBox { Layout.fillWidth: true; model: backend.screenNames; currentIndex: backend.islandScreenIndex; onActivated: backend.setIslandScreen(currentIndex) }
                                Label { text: "Частота выбранного монитора: " + Math.round(backend.monitorRefreshRate) + " Гц. Qt Quick синхронизирует кадры с обновлением этого дисплея."; color: "#71829a"; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                                Label { text: "Ширина: " + backend.islandWidth + " px"; color: "#9aa8bb" }
                                Slider { id: islandWidthSlider; Layout.fillWidth: true; from: 340; to: 720; stepSize: 10; value: backend.islandWidth; onPressedChanged: if (!pressed) backend.setIslandSize(Math.round(value), backend.islandHeight) }
                                Label { text: "Высота: " + backend.islandHeight + " px"; color: "#9aa8bb" }
                                Slider { id: islandHeightSlider; Layout.fillWidth: true; from: 56; to: 160; stepSize: 2; value: backend.islandHeight; onPressedChanged: if (!pressed) backend.setIslandSize(backend.islandWidth, Math.round(value)) }
                                Label { text: "Отступ сверху: " + backend.islandTop + " px"; color: "#9aa8bb" }
                                Slider { id: islandTopSlider; Layout.fillWidth: true; from: 0; to: 160; stepSize: 2; value: backend.islandTop; onPressedChanged: if (!pressed) backend.setIslandTop(Math.round(value)) }
                                Label { text: "Прозрачность: " + Math.round(backend.islandOpacity * 100) + "%"; color: "#9aa8bb" }
                                Slider { id: islandOpacitySlider; Layout.fillWidth: true; from: 0.35; to: 1.0; stepSize: 0.05; value: backend.islandOpacity; onPressedChanged: if (!pressed) backend.setIslandOpacity(value) }
                                Binding { target: islandWidthSlider; property: "value"; value: backend.islandWidth; when: !islandWidthSlider.pressed }
                                Binding { target: islandHeightSlider; property: "value"; value: backend.islandHeight; when: !islandHeightSlider.pressed }
                                Binding { target: islandTopSlider; property: "value"; value: backend.islandTop; when: !islandTopSlider.pressed }
                                Binding { target: islandOpacitySlider; property: "value"; value: backend.islandOpacity; when: !islandOpacitySlider.pressed }
                                CheckBox { text: "Плавные анимации острова"; checked: backend.animationsEnabled; onToggled: backend.setAnimationsEnabled(checked) }
                                Rectangle { Layout.fillWidth: true; height: 1; color: "#283344" }
                                Label { text: "Содержимое и поведение острова"; color: "#f3f6fc"; font.pixelSize: 17; font.bold: true }
                                Repeater {
                                    model: [
                                        { key: "hover_expand", text: "Раскрывать остров при наведении курсора" },
                                        { key: "show_title", text: "Показывать название трека" },
                                        { key: "show_artist", text: "Показывать исполнителя рядом с названием" },
                                        { key: "title_marquee", text: "Бегущая строка для длинных названий" },
                                        { key: "show_metrics", text: "Показывать загрузку процессора и памяти" },
                                        { key: "show_gpu", text: "Добавить загрузку видеокарты к метрикам" },
                                        { key: "dynamic_colors", text: "Подбирать цвета острова под его фон" }
                                    ]
                                    delegate: CheckBox {
                                        text: modelData.text
                                        onToggled: backend.setIslandOption(modelData.key, checked)
                                        Binding on checked { value: backend.islandOptions[modelData.key] === true }
                                    }
                                }
                                Label { Layout.fillWidth: true; text: "При включённом наведении кнопка «+» на острове закрепляет его в раскрытом виде, «−» снимает закрепление."; color: "#71829a"; wrapMode: Text.WordWrap; font.pixelSize: 11 }
                                Button { text: "Сбросить персональное оформление"; onClicked: backend.resetDesign() }
                                Rectangle { Layout.fillWidth: true; height: 1; color: "#283344" }
                                Label { text: "Поведение приложения"; color: "#f3f6fc"; font.pixelSize: 17; font.bold: true }
                                CheckBox { text: "Запускать Dynamic Island RU вместе с Windows"; checked: backend.autoStart; onToggled: backend.setAutoStart(checked) }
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
        Label { Layout.fillWidth: true; text: "Данные: %APPDATA%/DynamicIslandRU/data.json     ·     " + backend.page; color: "#66758b"; font.pixelSize: 11 }
    }
    Window {
        id: island
        readonly property bool expanded: backend.islandExpanded
        readonly property var opts: backend.islandOptions
        readonly property bool hasBackground: backend.islandBackground !== ""
        readonly property color tint: (opts.dynamic_colors && hasBackground) ? backend.islandAccent : win.accent
        readonly property bool metricsInRow: opts.show_metrics === true && backend.islandWidth >= 470
        readonly property string titleText: (opts.show_artist && backend.trackArtist) ? backend.trackArtist + " — " + backend.trackTitle : backend.trackTitle
        readonly property string metricsText: "CPU " + Math.round(backend.cpuPercent) + "%   RAM " + Math.round(backend.ramPercent) + "%" + ((opts.show_gpu && backend.gpuPercent >= 0) ? "   GPU " + backend.gpuPercent + "%" : "")
        readonly property int expandedExtraWidth: 130
        readonly property int expandedExtraHeight: 84
        width: backend.islandWidth + (expanded ? expandedExtraWidth : 0)
        height: backend.islandHeight + (expanded ? expandedExtraHeight : 0)
        x: Screen.virtualX + (Screen.width - width) / 2; y: Screen.virtualY + backend.islandTop
        opacity: backend.islandOpacity
        transientParent: null
        visible: backend.displayMode === "island" && backend.islandVisible; flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: "transparent"; title: "Dynamic Island RU"
        Component.onCompleted: backend.attachIslandWindow(island)
        Behavior on width { NumberAnimation { duration: backend.animationsEnabled ? backend.animationDuration(260) : 0; easing.type: Easing.OutCubic } }
        Behavior on height { NumberAnimation { duration: backend.animationsEnabled ? backend.animationDuration(260) : 0; easing.type: Easing.OutCubic } }
        Behavior on opacity { NumberAnimation { duration: backend.animationsEnabled ? backend.animationDuration(180) : 0 } }

        Rectangle { id: islandBody; anchors.fill: parent; radius: Math.min(30, backend.islandHeight / 2 + (island.expanded ? 6 : 0)); color: "#090c12"

            // Фон острова: обрезается по скруглённой форме через маску
            Item { id: islandBgLayer; anchors.fill: parent; visible: island.hasBackground
                layer.enabled: visible
                layer.effect: MultiEffect { maskEnabled: true; maskSource: islandBgMask; maskThresholdMin: 0.5; maskSpreadAtMin: 1.0 }
                AnimatedImage { anchors.fill: parent; source: backend.islandBackground; fillMode: Image.PreserveAspectCrop; clip: true; smooth: true; cache: false; playing: island.visible }
                Rectangle { anchors.fill: parent
                    gradient: Gradient { orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, 0.62) }
                        GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.36) }
                    }
                }
                Rectangle { anchors.fill: parent; color: Qt.rgba(island.tint.r, island.tint.g, island.tint.b, 0.14) }
            }
            Item { id: islandBgMask; anchors.fill: parent; visible: false; layer.enabled: true
                Rectangle { anchors.fill: parent; radius: islandBody.radius; color: "black" }
            }

            DragHandler {
                target: null
                acceptedButtons: Qt.LeftButton
                property point previousTranslation: Qt.point(0, 0)
                onActiveChanged: previousTranslation = Qt.point(0, 0)
                onTranslationChanged: {
                    const dx = translation.x - previousTranslation.x
                    const dy = translation.y - previousTranslation.y
                    island.x += dx
                    island.y += dy
                    previousTranslation = translation
                }
            }
            HoverHandler { id: islandHover; onHoveredChanged: hoverDelay.restart() }
            Timer { id: hoverDelay; interval: islandHover.hovered ? 120 : 450; onTriggered: backend.setIslandHover(islandHover.hovered) }
            TapHandler { acceptedButtons: Qt.LeftButton; onDoubleTapped: backend.toggleIslandExpanded() }

            // Верхняя строка: помещается даже при минимальной ширине 340 px
            RowLayout { id: islandTopRow; z: 1; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; height: backend.islandHeight; anchors.leftMargin: 18; anchors.rightMargin: 12; spacing: 8
                Rectangle { Layout.preferredWidth: 8; Layout.preferredHeight: 8; radius: 4; color: island.tint }
                MarqueeText { visible: island.expanded && island.opts.show_title === true; Layout.fillWidth: true; Layout.minimumWidth: 0; text: island.titleText; marquee: island.opts.title_marquee === true; color: "#f3f6fc" }
                Item { visible: !island.expanded || island.opts.show_title !== true; Layout.fillWidth: true }
                Label { text: Qt.formatTime(win.now, "HH:mm"); color: "#ffffff"; font.pixelSize: 15; font.bold: true }
                IslandButton { visible: island.expanded; tint: island.tint; text: backend.trackPlaying ? "⏸\uFE0E" : "▶\uFE0E"; onClicked: backend.togglePlayback() }
                IslandButton { tint: island.tint; text: "↩"; onClicked: backend.showApplication() }
                IslandButton { tint: island.tint; text: backend.islandPinned ? "−" : "+"; onClicked: backend.toggleIslandExpanded() }
            }

            // Раскрытая часть
            Item { id: islandExpandedPane; z: 1
                anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                anchors.top: islandTopRow.bottom; anchors.leftMargin: 18; anchors.rightMargin: 18; anchors.bottomMargin: 10
                opacity: island.expanded ? 1 : 0; visible: opacity > 0.01
                Behavior on opacity { NumberAnimation { duration: backend.animationsEnabled ? backend.animationDuration(200) : 0 } }
                ColumnLayout { anchors.fill: parent; spacing: 4
                    Label { Layout.fillWidth: true; text: backend.trackApp !== "" ? ((backend.trackArtist || "Исполнитель не указан") + "  ·  " + backend.trackApp) : backend.mediaStatus; color: "#c8d3e2"; font.pixelSize: 11; elide: Text.ElideRight }
                    RowLayout { Layout.fillWidth: true; spacing: 6
                        IslandButton { tint: island.tint; text: "⏮\uFE0E"; onClicked: backend.previousTrack() }
                        IslandButton { tint: island.tint; text: backend.trackPlaying ? "⏸\uFE0E" : "▶\uFE0E"; onClicked: backend.togglePlayback() }
                        IslandButton { tint: island.tint; text: "⏭\uFE0E"; onClicked: backend.nextTrack() }
                        Item { Layout.fillWidth: true }
                        Label { text: backend.trackTime; color: "#d5deec"; font.pixelSize: 12; font.bold: true }
                    }
                    Label { Layout.fillWidth: true
                        text: island.opts.show_metrics === true ? island.metricsText : (island.opts.hover_expand === true ? "Перетащите остров на другой монитор или выберите его в настройках" : "Двойной щелчок по острову — свернуть")
                        color: island.opts.show_metrics === true ? "#c8d3e2" : "#8d9bb0"; font.pixelSize: island.opts.show_metrics === true ? 11 : 10; elide: Text.ElideRight }
                }
            }

            // Рамка поверх фона
            Rectangle { anchors.fill: parent; z: 3; radius: islandBody.radius; color: "transparent"; border.width: 1; border.color: island.tint; enabled: false }
        }
    }
}
