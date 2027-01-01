// Apex clip popup: a click-through overlay, top right, gone after 3 s.
import QtQuick
import Quickshell
import Quickshell.Wayland
ShellRoot {
  PanelWindow {
    anchors { top: true; right: true }
    margins { top: 18; right: 0 }
    implicitWidth: 350; implicitHeight: 84
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "apex-toast"
    mask: Region {}
    Rectangle {
      id: card
      x: 360; y: 4; width: 320; height: 72; radius: 14
      color: "#050505"; border.color: "#2622d676"; opacity: 0
      Rectangle { width: 4; height: 40; x: 0; anchors.verticalCenter: parent.verticalCenter; color: "#22d676" }
      Repeater {
        model: 2
        Rectangle {
          id: ring; required property int index
          x: 14; y: 14; width: 44; height: 44; rotation: 45; color: "transparent"; border.width: 1.5; border.color: index ? "#ff3d4c" : "#22d676"; opacity: 0
          SequentialAnimation { running: true; PauseAnimation { duration: 260 + ring.index * 180 }
            ParallelAnimation {
              NumberAnimation { target: ring; property: "scale"; from: 0.5; to: 1.35; duration: 600; easing.type: Easing.OutCubic }
              NumberAnimation { target: ring; property: "opacity"; from: 0.9; to: 0; duration: 600 }
            }
          }
        }
      }
      Image { id: logo; x: 14; anchors.verticalCenter: parent.verticalCenter; width: 44; height: 44; smooth: true; mipmap: true; source: "file://" + Quickshell.env("APEX_LOGO") }
      Column {
        anchors { left: logo.right; leftMargin: 12; verticalCenter: parent.verticalCenter }
        spacing: 2
        Text { text: Quickshell.env("APEX_TITLE"); color: "#22d676"; font.pixelSize: 15; font.weight: Font.DemiBold }
        Text { text: Quickshell.env("APEX_TEXT"); color: "#e8ecea"; font.pixelSize: 12 }
      }
      Rectangle { id: bar; x: 14; y: 66; height: 2; radius: 1; color: "#22d676"; width: 292 }
    }
    SequentialAnimation {
      running: true
      ParallelAnimation {
        NumberAnimation { target: card; property: "x"; to: 12; duration: 420; easing.type: Easing.OutBack; easing.overshoot: 0.9 }
        NumberAnimation { target: card; property: "opacity"; to: 1; duration: 220 }
        NumberAnimation { target: logo; property: "scale"; from: 0.4; to: 1; duration: 520; easing.type: Easing.OutBack }
      }
      NumberAnimation { target: bar; property: "width"; to: 0; duration: 2300 }
      ParallelAnimation {
        NumberAnimation { target: card; property: "x"; to: 360; duration: 280; easing.type: Easing.InCubic }
        NumberAnimation { target: card; property: "opacity"; to: 0; duration: 280 }
      }
      ScriptAction { script: Qt.quit() }
    }
  }
}
