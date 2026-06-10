# Pixies 🧚

Instant proofreading for Wayland, powered by Gemini.

Select text anywhere (webmail, document, chat), press your shortcut, and a
floating window explains every mistake — without ever rewriting your style.
The corrected version is copied automatically: your selection is still
active, so a single `Ctrl+V` replaces the text.

## How it works

1. Select your text (the Wayland primary selection is enough, no need to copy)
2. Launch `pixies` (ideally via a global shortcut, see below)
3. The window lists every mistake: `« original » → « corrected »` plus a
   pedagogical explanation
4. The corrected version is already in your clipboard → `Ctrl+V`

Explanations follow the text's language: French for French text, English for
English text, and French for anything else.

The window starts small while loading, then resizes to fit the results
(scrolling beyond a maximum height). Without a selection, it opens with a
focused input area so you can paste your text right away.

## Requirements

- Wayland with `wl-clipboard` (`wl-paste` / `wl-copy`)
- A **free** Gemini API key: <https://aistudio.google.com/apikey>
  (the free tier is plenty for daily use)

## Installation

```sh
cargo install --path .
```

The binary lands in `~/.cargo/bin/pixies`.

## Configuration

Create `~/.config/pixies/config.toml`:

```toml
api_key = "your-api-key"
# Optional, defaults to gemini-flash-latest
# model = "gemini-flash-latest"
```

## Global shortcut (KDE)

System Settings → Shortcuts → Custom Shortcuts → Add a command:
`~/.cargo/bin/pixies`, then assign e.g. `Meta+G`.

Optional: to keep the window on top, add a KWin window rule on the `pixies`
window class with "Keep above other windows".

## Wayland notes

- Native Wayland window (no XWayland)
- Clipboard goes through `wl-clipboard` (KWin's `data-control` protocol):
  no permission dialogs
- No input injection: pasting stays a manual `Ctrl+V`, zero xdg portal
  friction
- `wl-copy` keeps serving the clipboard after the window closes, so the
  corrected text stays pasteable

## Roadmap / nice to have

- **Any provider, including local models**: swap the Gemini-specific client
  for the de facto standard OpenAI-compatible Chat Completions API with a
  configurable `base_url` + `api_key` + `model`. One client would then cover
  OpenRouter (500+ models), Ollama / LM Studio (local), LiteLLM proxies,
  Mistral, Groq… and Gemini itself, which also exposes an OpenAI-compatible
  endpoint.
- Firefox addon (right-click in any text field) as a phase 2
- Correction history
