# Maintainer: Erox <matrixsngh@gmail.com>
pkgname=apex-clips
pkgver=0.2.1
pkgrel=1
pkgdesc="Game clipping and screenshots for Linux"
arch=(x86_64)
url="https://github.com/exotic-erox/apex"
license=('GPL-3.0-only' 'OFL-1.1')
depends=(gpu-screen-recorder ffmpeg libnotify xdg-utils pipewire libpulse vosk-api curl unzip)
# package installs update through pacman, not the in-app updater
makedepends=(cargo)
optdepends=('grim: screenshots' 'wl-clipboard: copy to clipboard' 'zenity: folder picker' 'quickshell: clip popup' 'hyprland: global keybinds and game detection')
source=("$pkgname-$pkgver.tar.gz::$url/archive/refs/tags/v$pkgver.tar.gz")
sha256sums=('SKIP')

prepare() {
  cd "apex-$pkgver"
  cargo fetch --locked --target "$CARCH-unknown-linux-gnu"
}
build() {
  cd "apex-$pkgver"
  cargo build --frozen --release
}
check() {
  cd "apex-$pkgver"
  cargo test --frozen --release
}
package() {
  cd "apex-$pkgver"
  install -Dm755 target/release/apex "$pkgdir/usr/bin/apex"
  install -Dm644 apex.desktop "$pkgdir/usr/share/applications/apex.desktop"
  install -Dm644 apex.png "$pkgdir/usr/share/icons/hicolor/256x256/apps/apex.png"
  install -Dm644 fonts/OFL.txt "$pkgdir/usr/share/licenses/$pkgname/OFL.txt"
  install -Dm644 THIRD_PARTY.md "$pkgdir/usr/share/licenses/$pkgname/THIRD_PARTY.md"
}
