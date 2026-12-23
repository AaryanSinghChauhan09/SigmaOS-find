# SigmaOS Find

Local, on-device semantic file search for [SigmaOS](https://sigmaos.org). Press `SUPER + CTRL + G`, describe what
you're looking for, and SigmaOS Find finds it: *a dog on the beach* finds the photo, *the clause about pets in the lease*
finds the page of the PDF, *where they talk about sleep* finds the moment in the recording. Photos, screenshots (with
the text on them), PDFs (scans too), documents (txt, md, html, docx, odt, epub), audio, video and, opt-in, code.
Nothing leaves the machine.

![SigmaOS Find searching "the clause about pets in the lease": the lease PDF found at the page, with the matched passage under the page preview](assets/screenshot.png)

The window follows your SigmaOS theme and font, live. Results open where the match is: the video at the second,
the PDF at the page, the code at the line.

## Install

From this checkout (an AUR package follows):

```bash
./install.sh
```

That builds SigmaOS Find, fetches llama.cpp's prebuilt engine (30 MB, no compiling) and opens the window, which walks you
through the rest: it downloads the model files (865 MB), asks which folders to index, and writes the window rules
and autostart line to `~/.config/hypr/sigmaos_find.lua`, with the `SUPER + CTRL + G` shortcut if you want it. Opening SigmaOS Find from the app launcher does the same on a first
run; `sigmaos-find setup` asks the same questions in a terminal. `sigmaos-find doctor` checks everything afterwards;
`sigmaos-find uninstall` takes it all out again. Ctrl+, in the window opens the settings.

## Use

- `SUPER + CTRL + G` (or `sigmaos-find toggle`) shows the search window; `Esc` hides it. `↑ ↓` move, `Enter` opens at the
  match, `Ctrl + Enter` reveals in the file manager, `Ctrl + C` copies the file, `Tab` cycles the kind filter.
- A query starting with `code:` searches the code index (`code: retry with backoff`).
- `sigmaos-find search "payment declined error"` does the same from a terminal (`--json`, `--kind pdf,doc`).
- `sigmaos-find index ~/Pictures ~/Documents --code ~/dev` picks folders; `sigmaos-find status`, `sigmaos-find watch`, `sigmaos-find pause`, `sigmaos-find resume`.
- New and changed files are searchable a few seconds after they land. Indexing pauses in the power-saver profile
  (`~/.config/sigmaos-find/config.toml` has the knobs).

## How it works

EmbeddingGemma 2 (text, vision and audio in one 768-dimension space) runs on llama.cpp with Vulkan, CUDA or the CPU.
`sigmaos-findd` watches the chosen folders, reads what changed (poppler, tesseract, ffmpeg, all already on SigmaOS), embeds it
in a worker that exits when the queue is empty, and answers searches over a socket: nearest vectors plus exact
keywords (FTS5), fused and gated so only matches that stand out are shown. `sigmaos-find-app` is a native GPUI Kit window that follows
your SigmaOS theme. Developer notes are in [AGENTS.md](AGENTS.md).

## Credits

SigmaOS Find is MIT licensed ([LICENSE](LICENSE)). The model is [EmbeddingGemma 2](https://huggingface.co/google/embeddinggemma-2) by Google
DeepMind, under the Apache License 2.0 and the [Gemma Prohibited Use Policy](https://ai.google.dev/gemma/prohibited_use_policy),
in [ggml-org's GGUF conversion](https://huggingface.co/ggml-org/embeddinggemma-2-GGUF); it is downloaded at setup, not
shipped with SigmaOS Find. It runs on [llama.cpp](https://github.com/ggml-org/llama.cpp) (MIT). Details in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
## Documentation

Wiki documentation is available in the SigmaOS Wiki Staging repository:

- [SigmaOS Wiki Staging](https://github.com/AaryanSinghChauhan09/sigmaos-wiki-staging#SigmaOS-find) - Full Wiki documentation for all SigmaOS components

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

Related SigmaOS **sigmaos** repositories:

- [SigmaOS-aether](https://github.com/AaryanSinghChauhan09/SigmaOS-aether) — Aether - visual theming app: wallpaper color extraction (median-cut palette) applied as desktop-wide themes (Wails)
- [SigmaOS-aether.nvim](https://github.com/AaryanSinghChauhan09/SigmaOS-aether.nvim) — Neovim aether plugin for SigmaOS
- [SigmaOS-amiga-screensaver](https://github.com/AaryanSinghChauhan09/SigmaOS-amiga-screensaver) — Amiga demo screensaver component — plays packaged FS-UAE demo disks under /usr/share when selected in Appearance > Branding > Screensaver
- [SigmaOS-app-env](https://github.com/AaryanSinghChauhan09/SigmaOS-app-env) — Application runtime environment manager — sandboxed app profiles (env vars, filesystem mounts, network access, resource hints) that generate launch commands
- [SigmaOS-arch](https://github.com/AaryanSinghChauhan09/SigmaOS-arch) — arch(1)-compatible machine hardware name printer

## Depends on

- [SigmaOS-system](https://github.com/AaryanSinghChauhan09/SigmaOS-system) — Base system orchestration, process supervision, and resource management
