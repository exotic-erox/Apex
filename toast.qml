import QtQuick
import Quickshell
import Quickshell.Wayland
ShellRoot {
  PanelWindow {
    id: win
    readonly property string thumb: Quickshell.env("APEX_THUMB") || ""
    anchors { top: true; right: true }
    margins { top: 18; right: 0 }
    implicitWidth: 410; implicitHeight: 100
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "apex-toast"
    mask: Region {}
    Item {
      id: card
      x: 420; y: 4; width: 386; height: 88; opacity: 0
      Canvas {
        anchors.fill: parent
        onPaint: {
          var c = getContext("2d"), w = width, h = height, k = 16
          c.reset()
          c.beginPath(); c.moveTo(k, 0.5); c.lineTo(w - 0.5, 0.5); c.lineTo(w - 0.5, h - k); c.lineTo(w - k, h - 0.5); c.lineTo(0.5, h - 0.5); c.lineTo(0.5, k); c.closePath()
          c.fillStyle = "#050505"; c.fill()
          c.strokeStyle = "#1e2023"; c.lineWidth = 1; c.stroke()
          c.strokeStyle = "#22d676"; c.lineWidth = 3
          c.beginPath(); c.moveTo(0, k); c.lineTo(k, 0); c.stroke()
          c.strokeStyle = "#ff3d4c"
          c.beginPath(); c.moveTo(w - k, h); c.lineTo(w, h - k); c.stroke()
        }
      }
      Image { id: logo; x: 16; anchors.verticalCenter: parent.verticalCenter; width: 46; height: 46; smooth: true; mipmap: true; source: "file://" + Quickshell.env("APEX_LOGO") }
      Column {
        anchors { left: logo.right; leftMargin: 14; right: shot.visible ? shot.left : parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
        spacing: 3
        Text { text: "APEX"; color: "#868c94"; font.pixelSize: 10; font.letterSpacing: 3; font.weight: Font.DemiBold }
        Text { width: parent.width; elide: Text.ElideRight; text: Quickshell.env("APEX_TITLE"); color: "#edeff1"; font.pixelSize: 16; font.weight: Font.DemiBold }
        Text { width: parent.width; elide: Text.ElideRight; text: Quickshell.env("APEX_TEXT"); color: "#868c94"; font.pixelSize: 12 }
      }
      Image { id: shot; visible: win.thumb !== ""; source: win.thumb; cache: false; fillMode: Image.PreserveAspectCrop; clip: true; width: 96; height: 54; anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter } }
      Rectangle { id: bar; x: 22; y: 84; height: 2; color: "#22d676"; width: 340 }
      Rectangle { id: sweep; x: 0; y: 1; width: 3; height: 86; color: "#22d676"; opacity: 0 }
    }
    SequentialAnimation {
      running: true
      ParallelAnimation {
        NumberAnimation { target: card; property: "x"; to: 12; duration: 360; easing.type: Easing.OutQuint }
        NumberAnimation { target: card; property: "opacity"; to: 1; duration: 200 }
        SequentialAnimation {
          PauseAnimation { duration: 200 }
          ParallelAnimation {
            NumberAnimation { target: sweep; property: "x"; from: 0; to: 382; duration: 420; easing.type: Easing.InOutCubic }
            NumberAnimation { target: sweep; property: "opacity"; from: 0.6; to: 0; duration: 420 }
          }
        }
      }
      NumberAnimation { target: bar; property: "width"; to: 0; duration: 2600 }
      ParallelAnimation {
        NumberAnimation { target: card; property: "x"; to: 420; duration: 240; easing.type: Easing.InCubic }
        NumberAnimation { target: card; property: "opacity"; to: 0; duration: 240 }
      }
      ScriptAction { script: Qt.quit() }
    }
  }
}
