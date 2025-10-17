{ lib, rustPlatform, pkg-config, systemd, wayland, wayland-protocols, version ? "git" }:
rustPlatform.buildRustPackage {
  pname = "niriidle";
  inherit version;
  src = ../.;

  cargoLock = {
    lockFile = ../Cargo.lock;
  };

  nativeBuildInputs = [ pkg-config ];
  buildInputs = [ systemd wayland wayland-protocols ];

  postInstall = ''
    mkdir -p $out/lib/systemd/user
    cp ${../systemd/hypridle.service} $out/lib/systemd/user/niriidle.service
    mkdir -p $out/share/hypr
    cp ${../assets/example.conf} $out/share/niriidle/config.kdl || true
  '';

  meta = {
    homepage = "https://github.com/hyprwm/niriidle";
    description = "An idle management daemon for Wayland (Niri-first)";
    license = lib.licenses.bsd3;
    platforms = lib.platforms.linux;
    mainProgram = "niriidle";
  };
}
