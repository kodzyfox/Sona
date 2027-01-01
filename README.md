**English** · [Русский](README.ru.md)

# Sona

Dictate directly into your apps. Sona turns speech into text offline with [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). No account required.

**Download**　[Windows x64 (.exe)](https://github.com/kodzyfox/Sona/releases/download/v1.2.0/Sona-1.2.0-windows-x86_64.exe) · [macOS Apple Silicon (.dmg)](https://github.com/kodzyfox/Sona/releases/download/v1.2.0/Sona-1.2.0-macOS-arm64.dmg)

**Linux x64 · Beta**　[.deb](https://github.com/kodzyfox/Sona/releases/download/v1.2.0/Sona-1.2.0-linux-x86_64.deb) · [AppImage](https://github.com/kodzyfox/Sona/releases/download/v1.2.0/Sona-1.2.0-linux-x86_64.AppImage)

Use the .deb on Ubuntu 24.04 or make the AppImage executable. Install `xdotool` for X11 or `wl-clipboard` for Wayland. On Wayland, copy the shortcut command from Settings, bind it in your desktop settings and paste manually.

<p align="center">
  <img src="docs/assets/en-dictation.png" width="600" alt="Sona dictation screen with microphone and recent transcripts">
</p>

## Start dictating

1. Allow microphone access. On macOS, enable Accessibility for Sona.
2. Click a text field and hold **Fn** on Mac or **Ctrl + Shift + Space** on Windows and Linux X11.
3. Speak, then release to insert the text. On [Wayland](GUIDE.ru.md#поддержка-систем), use the system shortcut twice and paste manually.

English, Russian and Ukrainian come built in. Download more languages in Settings, add names to your dictionary or transcribe audio files.

[Website](https://kodzyfox.github.io/Sona/?lang=en) · [14-second demo](docs/media/sona-promo.mp4) · [Full guide in Russian](GUIDE.ru.md) · [GPL-3.0-or-later](LICENSE)
