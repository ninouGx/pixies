#!/bin/sh
# Installs the pixies binary, desktop entry, icon, and the KWin window rule
# (keep above + no focus stealing) so the window overlays without taking
# keyboard focus away from the app you are correcting.
set -eu

cd "$(dirname "$0")/.."

cargo install --path .

install -Dm644 packaging/pixies.desktop \
    "$HOME/.local/share/applications/pixies.desktop"
install -Dm644 packaging/pixies-overlay.desktop \
    "$HOME/.local/share/applications/pixies-overlay.desktop"
install -Dm644 packaging/pixies.svg \
    "$HOME/.local/share/icons/hicolor/scalable/apps/pixies.svg"

# KWin rule for the overlay class (window shown over a live selection):
# keep it above others and refuse it keyboard focus. Focus stealing
# prevention cannot do this: a window launched via a global shortcut gets a
# valid xdg-activation token, so KWin legitimately focuses it.
if command -v kwriteconfig6 >/dev/null 2>&1; then
    rule="pixies-overlay"
    kwriteconfig6 --file kwinrulesrc --group "$rule" --key Description "Pixies overlay"
    kwriteconfig6 --file kwinrulesrc --group "$rule" --key wmclass "pixies-overlay"
    kwriteconfig6 --file kwinrulesrc --group "$rule" --key wmclassmatch 1
    kwriteconfig6 --file kwinrulesrc --group "$rule" --key types 1
    kwriteconfig6 --file kwinrulesrc --group "$rule" --key above true
    kwriteconfig6 --file kwinrulesrc --group "$rule" --key aboverule 2
    kwriteconfig6 --file kwinrulesrc --group "$rule" --key acceptfocus false
    kwriteconfig6 --file kwinrulesrc --group "$rule" --key acceptfocusrule 2
    kwriteconfig6 --file kwinrulesrc --group "$rule" --key fsplevel --delete 2>/dev/null || true
    kwriteconfig6 --file kwinrulesrc --group "$rule" --key fsplevelrule --delete 2>/dev/null || true
    rules=$(kreadconfig6 --file kwinrulesrc --group General --key rules)
    case ",$rules," in
        *",$rule,"*) ;;
        *) kwriteconfig6 --file kwinrulesrc --group General --key rules "${rules:+$rules,}$rule" ;;
    esac
    count=$(kreadconfig6 --file kwinrulesrc --group General --key rules | tr ',' '\n' | wc -l)
    kwriteconfig6 --file kwinrulesrc --group General --key count "$count"
    qdbus org.kde.KWin /KWin org.kde.KWin.reconfigure || true
    echo "KWin rule installed (keep above + no focus stealing)."
else
    echo "kwriteconfig6 not found: skip KWin rule (KDE only)." >&2
fi

echo "Installed. Bind a global shortcut to: $HOME/.cargo/bin/pixies"
