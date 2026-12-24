<div align="center">

<img src="docs/banner.png" alt="Game Translator: subtitles in your language on top of your games" width="100%">

**Live on-screen translation for video games that are only available in English.**

[**Download**](../../releases/latest) · [Español](README.md)

</div>

Game Translator reads the text on your screen with Windows OCR, translates it with DeepL and shows the result next to the original. It does not modify the game. The app interface is in Spanish.

## Features

- Translate selected areas only, or the whole screen.
- Change size, color and position, or drag translations on screen and resize them with the mouse wheel.
- One profile per game, global hotkeys and a tray icon.
- Exclude chat, minimap, key prompts and counters.
- English to Spanish by default. Swap both languages in one click, or choose others.
- Install a missing Windows OCR language from the app, with a built-in reading test.

## Requirements

- 64-bit Windows 10 (version 2004 or later) or Windows 11.
- The game in **windowed** or **borderless** mode.
- A free DeepL API key.

## Getting started

1. **Get a free key.** Choose the free API option at [deepl.com/pro-api](https://www.deepl.com/pro-api#api-pricing), then copy your key from [API Keys](https://www.deepl.com/your-account/keys). DeepL's free plan includes an amount of text at no cost; see the plans page for the current allowance. Keep the key private.
2. **Download** the `.exe` from [Releases](../../releases/latest) and open it. It is not code-signed, so Windows may show a warning.
3. **Add the key** in *Idioma y DeepL* and press *Guardar clave*.
4. **Check the game language** in the same page. If its reader is missing, press *Instalar lector* and accept the Windows prompt. The app shows the current step, elapsed time and the percentage reported by Windows.
5. **Choose the game window** in *Inicio*, then *Por zonas* (areas) or *Toda la pantalla* (whole screen). For areas, press *Marcar zona* in *Zonas* and drag over the text.
6. **Start** with *Iniciar traducción* or `Ctrl + Alt + T`.

Place translations below the original text or over it, and give each area its own size, color, weight, outline, shadow and background in *Apariencia*.

`Ctrl + Alt + H` shows or hides translations. `Ctrl + Alt + G` opens the app.

## Privacy

Detected text is sent to DeepL; images are not. Settings and the key, encrypted by Windows, are stored in `%LOCALAPPDATA%\GameTranslator`. Remove them with *Datos → Borrar todo*.

## Build from source

Requires [Rust](https://rustup.rs) (MSVC) and Visual Studio Build Tools with the Windows SDK.

```powershell
cargo build --release --locked
```

## License

© 2026 Faber Gomez. All rights reserved. Free to use and the source is viewable, but you may **not** modify, republish, sell or rebrand it without written permission. See the [full license](LICENSE).

**Want to modify it or reuse part of the code?** Ask in an [issue](../../issues), describe your plan, and wait for the author's written permission.

Approved changes are proposed here through a pull request, and the author decides whether to merge them. Permission does not include publishing a separate version unless the author expressly says so.

The source is visible, but this is not open source software. This repository is the only official download source.

<sub>Independent project, not affiliated with DeepL or any game mentioned.</sub>
