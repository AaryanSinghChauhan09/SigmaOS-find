# Third-Party Notices — SigmaOS Find

SigmaOS Find embeds or downloads the following third-party components. Their licenses are reproduced here as required.

## EmbeddingGemma 2 (model weights)

- **Project**: `ggml-org/embeddinggemma-2-GGUF` (Google DeepMind)
- **License**: Apache License 2.0
- **Files used**: `embeddinggemma-2-Q8_0.gguf`, `mmproj-embeddinggemma-2-Q8_0.gguf` (pinned revision `bfcd298762cc34d0357ece5ebdd31791a3a374d8`)
- **Distribution**: downloaded at setup time by `scripts/fetch-models.sh` (or `sigmaos-find setup`) to `~/.local/share/sigmaos-find/models`, or bundled in the `sigmaos-find-bin` package under `/usr/share/licenses/sigmaos-find`.

Apache License 2.0 full text: https://www.apache.org/licenses/LICENSE-2.0

## llama.cpp (inference engine)

- **Project**: `ggml-org/llama.cpp`
- **License**: MIT
- **Version used**: pinned engine tag `b11635` (see `scripts/fetch-engine.sh`; never below `b11584`)
- **Distribution**: prebuilt release tarballs fetched by `scripts/fetch-engine.sh` to `~/.local/share/sigmaos-find/engine/<tag>-<flavor>`; bundled in the `sigmaos-find-bin` package under `/usr/lib/sigmaos-find/engine`. SigmaOS Find does not compile or patch llama.cpp; it loads its `libllama.so`/`libmtmd.so` at runtime.

MIT License full text: https://opensource.org/licenses/MIT

## Other runtime dependencies

SigmaOS Find also invokes system tools (`ffmpeg`, `pdftotext`/`pdftoppm`, `tesseract`, `pandoc` when installed) and uses the GPUI Kit git dependency (see `Cargo.toml`, pinned revision). Those components retain their own licenses; see each project's repository for terms.

---

*This file must be kept in step with the pins in `scripts/fetch-engine.sh`, `scripts/fetch-models.sh`, and `packaging/PKGBUILD`.*
