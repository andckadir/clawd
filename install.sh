#!/bin/sh
# Clawd'ı derler, ~/.local/bin'e kurar ve uygulama menüsüne ekler.
set -eu
cd "$(dirname "$0")"
cargo build --release
install -Dm755 target/release/clawd "$HOME/.local/bin/clawd"
install -Dm644 clawd.svg "$HOME/.local/share/icons/hicolor/scalable/apps/clawd.svg"
mkdir -p "$HOME/.local/share/applications"
cat > "$HOME/.local/share/applications/dev.clawd.Clawd.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Clawd
Comment=A crab that lives on your desktop
Comment[tr]=Masaüstünde yaşayan yengeç
Exec="$HOME/.local/bin/clawd"
Icon=clawd
Categories=Utility;
Actions=chat;control;settings;quit;

[Desktop Action chat]
Name=Chat
Name[tr]=Sohbet
Exec="$HOME/.local/bin/clawd" chat

[Desktop Action control]
Name=Control with keyboard
Name[tr]=Klavyeyle kontrol et
Exec="$HOME/.local/bin/clawd" control

[Desktop Action settings]
Name=Settings
Name[tr]=Ayarlar
Exec="$HOME/.local/bin/clawd" settings

[Desktop Action quit]
Name=Quit
Name[tr]=Kapat
Exec="$HOME/.local/bin/clawd" quit
EOF
echo "Kuruldu / Installed: clawd"
