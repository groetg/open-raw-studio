# Ontwikkelomgeving voor NixOS: `nix-shell` in deze map.
# Op Windows of Mac: installeer Rust via https://rustup.rs
{ pkgs ? import <nixpkgs> {} }:
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [ cargo rustc clippy rustfmt pkg-config wrapGAppsHook3 ];
  # Systeembibliotheken voor het venster van de viewer (Tauri, WebKitGTK).
  buildInputs = with pkgs; [
    poppler-utils
    webkitgtk_4_1 gtk3 libsoup_3 glib cairo pango gdk-pixbuf atk librsvg openssl
    glib-networking
  ];
  shellHook = ''
    export GIO_MODULE_DIR=${pkgs.glib-networking}/lib/gio/modules/
    export XDG_DATA_DIRS=${pkgs.gsettings-desktop-schemas}/share/gsettings-schemas/${pkgs.gsettings-desktop-schemas.name}:${pkgs.gtk3}/share/gsettings-schemas/${pkgs.gtk3.name}:$XDG_DATA_DIRS
    # Voorkomt een leeg venster op sommige grafische kaarten.
    export WEBKIT_DISABLE_DMABUF_RENDERER=1
  '';
}
