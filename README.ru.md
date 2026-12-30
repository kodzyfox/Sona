[English](README.md) · **Русский**

# Sona

Диктуй прямо в поле ввода. Sona распознаёт речь на устройстве с помощью [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). Интернет и аккаунт для диктовки не нужны.

**Скачать**　[Windows x64 (.exe)](https://github.com/kodzyfox/Sona/releases/download/v1.0.0/Sona-1.0.0-windows-x86_64.exe) · [macOS Apple Silicon (.dmg)](https://github.com/kodzyfox/Sona/releases/download/v1.0.0/Sona-1.0.0-macOS-arm64.dmg) · [Собрать для Linux](https://github.com/kodzyfox/Sona/actions/workflows/build-linux.yml)

<p align="center">
  <img src="docs/media/dictation.png" width="600" alt="Окно Sona с микрофоном и последними диктовками">
</p>

## Как начать

1. Разреши доступ к микрофону. На macOS включи для Sona «Универсальный доступ».
2. Поставь курсор в поле ввода и удерживай **Fn** на Mac или **Ctrl + Shift + Пробел** на Windows и Linux X11.
3. Продиктуй текст и отпусти клавиши для вставки. На [Wayland](GUIDE.ru.md#поддержка-систем) используй `sona --toggle` и вставляй текст вручную.

Русский, английский и украинский уже доступны. Другие языки можно скачать в настройках. В Sona также есть личный словарь и расшифровка аудиофайлов.

[Сайт](https://kodzyfox.github.io/Sona/?lang=ru) · [Демо · 14 секунд](docs/media/sona-promo.mp4) · [Подробное руководство](GUIDE.ru.md) · [GPL-3.0-or-later](LICENSE)
