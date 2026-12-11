# Local build from this checkout (no push needed). Run from the repo root:
#   BUILDDIR=/tmp/lpz-build makepkg -sif      (BUILDDIR is required: default $startdir/src is the Rust code)
pkgname=launcher-pizdos
pkgver=$(sed -n 's/^version = "\(.*\)"/\1/p' "$startdir/Cargo.toml" | head -1 | tr - _)
pkgrel=1
pkgdesc='Launcher de jocuri Windows pe Linux (umu-run + GE-Proton)'
arch=(x86_64)
license=('GPL-3.0-or-later')
depends=(webkit2gtk-4.1 gtk3 umu-launcher 7zip innoextract curl)
makedepends=(cargo nodejs npm git)
optdepends=('winetricks: dependențe Windows în prefix')
options=(!lto)

prepare() {
  [ "$srcdir" != "$startdir/src" ] || { echo "Setează BUILDDIR=/tmp/... (src/ e codul Rust)" >&2; return 1; }
  cd "$startdir"
  npm --prefix ui ci
}

build() {
  cd "$startdir"
  cargo build --release --locked
}

package() {
  cd "$startdir"
  install -Dm755 target/release/launcher-pizdos "$pkgdir/usr/bin/launcher-pizdos"
  install -Dm644 launcher-pizdos.desktop "$pkgdir/usr/share/applications/launcher-pizdos.desktop"
  install -Dm644 icons/icon.png "$pkgdir/usr/share/icons/hicolor/256x256/apps/launcher-pizdos.png"
}
