# SigmaOS Find's everyday commands. `just` lists them.
alias c := check
alias t := test
alias v := version
alias b := build
alias d := dev

set shell := ["bash", "-euo", "pipefail", "-c"]

# Throwaway daemons (eval, sandbox) live here, with their own runtime, config and cache dirs, so they never touch
# the real sigmaos-findd service or its index. They are always stopped by PID, never by name.
sandbox := env("TMPDIR", "/tmp") / "sigmaos-find-sandbox"

default:
    @just --list --unsorted

# --- setup -------------------------------------------------------------------------------------------------------

# Without the fetched engine the build falls back to the system llama.cpp, so fetch before building.
# Fetch the pinned llama.cpp engine: vulkan, cpu, cuda-13.4 or rocm-10.0
engine flavor="vulkan":
    scripts/fetch-engine.sh {{ flavor }}

# Download the pinned EmbeddingGemma 2 model files (resumable, SHA-256 checked, reuses the HF cache)
models:
    scripts/fetch-models.sh

# Engine and models: everything a fresh checkout needs before `just build`
bootstrap: engine models

# Build the test media for `just eval` into evals/testbed (needs espeak-ng and ffmpeg; downloads a few photos)
testbed:
    evals/make-testbed.sh

# --- build and run -----------------------------------------------------------------------------------------------

# Release build of sigmaos-find, sigmaos-findd and sigmaos-find-app
build:
    cargo build --release

# The window (debug build), against whichever daemon is running
dev:
    cargo run -p sigmaos-find-app

# Build the Arch package from this checkout (packaging/sigmaos-find-*.pkg.tar.zst); install it with `sudo pacman -U`
package:
    #!/bin/bash
    set -euo pipefail
    ver=$(sed -n 's/^pkgver=//p' packaging/PKGBUILD)
    # makepkg uses a source it already has: the working tree, laid out as the release tarball would be.
    git ls-files -co --exclude-standard -z | tar --null -T - --transform "s,^,sigmaos-find-$ver/," -czf "packaging/sigmaos-find-$ver.tar.gz"
    cd packaging && makepkg -f --cleanbuild
    ls -1 "$PWD"/sigmaos-find-"$ver"-*.pkg.tar.zst

# Install for this user (binaries, desktop entry), then set up in the window
install *args:
    ./install.sh {{ args }}

# update the version number (x.y.z | patch | minor | major) for app
version VER:
    cargo set-version {{ if VER =~ "^(patch|minor|major)$" { "--bump " + VER } else { VER } }}

# --- quality -----------------------------------------------------------------------------------------------------

fmt:
    cargo fmt --all

# Clippy over everything, warnings as errors
lint:
    cargo clippy --release --workspace --all-targets -- -D warnings

# Tests with cargo-nextest (`just test ci`: no fail-fast, JUnit report), then doctests, which nextest doesn't run
test profile="default":
    cargo nextest run --release --workspace --profile {{ profile }} --show-progress only
    cargo test --release --workspace --doc

# What CI would run: formatting, lints, tests
check:
    cargo fmt --all
    just lint
    just test

# The pinned engine still gives the reference vectors (≥ 0.999 cosine); run after bumping the engine tag
golden:
    cargo run --release -p sigmaos-find-embed --bin embed-spike -- golden evals/reference

# Search latency on synthetic indexes of these sizes (built once into ~/.cache/sigmaos-find/bench), plus the query encoder
bench sizes="10000 100000 300000":
    cargo run --release -p sigmaos-find-cli --bin sigmaos-find -- bench {{ sizes }}

# A throwaway daemon indexes a copy of evals/testbed outside git (inside a repo only screenshots are read), then
# stops. Exits non-zero when any query misses its file, like `sigmaos-find eval`.
# Recall@1 and @5 over evals/queries.json on the testbed
eval: build
    #!/bin/bash
    set -euo pipefail
    dir="{{ sandbox }}/eval"
    rm -rf "$dir" && mkdir -p "$dir/run" "$dir/config/sigmaos-find"
    cp -r evals/testbed "$dir/testbed"
    printf '[index]\nfolders = ["%s"]\n' "$dir/testbed" > "$dir/config/sigmaos-find/config.toml"
    export XDG_RUNTIME_DIR="$dir/run" XDG_CONFIG_HOME="$dir/config" XDG_CACHE_HOME="$dir/cache" SIGMAOS_FIND_INDEX="$dir/index.sqlite"
    target/release/sigmaos-findd > "$dir/sigmaos-findd.log" 2>&1 &
    pid=$!
    trap 'kill $pid 2>/dev/null' EXIT
    for _ in $(seq 50); do [[ -S $dir/run/sigmaos-find.sock ]] && break; sleep 0.1; done
    timeout 600 target/release/sigmaos-find watch > /dev/null
    target/release/sigmaos-find eval

# --- sandbox: a throwaway daemon and window on any folder ----------------------------------------------------------

# Index FOLDER with a throwaway daemon (`just sandbox ~/Pictures`); `just sandbox-app` opens a window on it
sandbox folder: build
    #!/bin/bash
    set -euo pipefail
    dir="{{ sandbox }}/run-$(basename "{{ folder }}")"
    [[ -f {{ sandbox }}/sigmaos-findd.pid ]] && kill "$(cat {{ sandbox }}/sigmaos-findd.pid)" 2>/dev/null || true
    mkdir -p "$dir/run" "$dir/config/sigmaos-find"
    printf '[index]\nfolders = ["%s"]\n' "$(realpath "{{ folder }}")" > "$dir/config/sigmaos-find/config.toml"
    ln -sfn "$dir" "{{ sandbox }}/current"
    export XDG_RUNTIME_DIR="$dir/run" XDG_CONFIG_HOME="$dir/config" XDG_CACHE_HOME="$dir/cache" SIGMAOS_FIND_INDEX="$dir/index.sqlite"
    target/release/sigmaos-findd > "$dir/sigmaos-findd.log" 2>&1 &
    echo $! > "{{ sandbox }}/sigmaos-findd.pid"
    echo "sigmaos-findd $(cat {{ sandbox }}/sigmaos-findd.pid) indexing {{ folder }}; log: $dir/sigmaos-findd.log"
    echo "CLI against it: SIGMAOS_FIND_SOCKET=$dir/run/sigmaos-find.sock SIGMAOS_FIND_INDEX=$dir/index.sqlite target/release/sigmaos-find status"

# A dev window on the sandbox daemon
sandbox-app:
    #!/bin/bash
    set -euo pipefail
    dir="$(readlink -f "{{ sandbox }}/current")"
    export SIGMAOS_FIND_SOCKET="$dir/run/sigmaos-find.sock" XDG_CONFIG_HOME="$dir/config" SIGMAOS_FIND_INDEX="$dir/index.sqlite"
    cargo build -p sigmaos-find-app
    target/debug/sigmaos-find-app &
    echo $! > "{{ sandbox }}/sigmaos-find-app.pid"
    echo "sigmaos-find-app $(cat {{ sandbox }}/sigmaos-find-app.pid) on $dir"

# Stop the sandbox daemon and window (by PID; the real service is left alone)
# The fake home (evals/make-home.sh) is made once under the sandbox dir; paths and dates then look like real use.
# Daemon on a realistic fake home as $HOME; then `just demo-app`, and `just sandbox-stop` stops both
demo: build
    #!/bin/bash
    set -euo pipefail
    home="{{ sandbox }}/home"
    [[ -d $home/Documents ]] || evals/make-home.sh "$home"
    [[ -f {{ sandbox }}/sigmaos-findd.pid ]] && kill "$(cat {{ sandbox }}/sigmaos-findd.pid)" 2>/dev/null || true
    mkdir -p "$home/run"
    # The real models, found before HOME changes.
    models="${SIGMAOS_FIND_MODELS:-$HOME/.local/share/sigmaos-find/models}"
    HOME="$home" XDG_CONFIG_HOME="$home/.config" XDG_CACHE_HOME="$home/.cache" XDG_DATA_HOME="$home/.local/share" \
      XDG_RUNTIME_DIR="$home/run" SIGMAOS_FIND_MODELS="$models" \
      target/release/sigmaos-findd > "{{ sandbox }}/demo.log" 2>&1 &
    echo $! > "{{ sandbox }}/sigmaos-findd.pid"
    echo "sigmaos-findd $(cat {{ sandbox }}/sigmaos-findd.pid) on $home; log: {{ sandbox }}/demo.log"

# The window (debug build) on the `just demo` home
demo-app:
    #!/bin/bash
    set -euo pipefail
    home="{{ sandbox }}/home"
    cargo build -p sigmaos-find-app
    HOME="$home" XDG_CONFIG_HOME="$home/.config" XDG_CACHE_HOME="$home/.cache" XDG_DATA_HOME="$home/.local/share" \
      SIGMAOS_FIND_SOCKET="$home/run/sigmaos-find.sock" target/debug/sigmaos-find-app &
    echo $! > "{{ sandbox }}/sigmaos-find-app.pid"
    echo "sigmaos-find-app $(cat {{ sandbox }}/sigmaos-find-app.pid) on $home"

sandbox-stop:
    #!/bin/bash
    for f in "{{ sandbox }}"/sigmaos-findd.pid "{{ sandbox }}"/sigmaos-find-app.pid; do
      [[ -f $f ]] || continue
      pid=$(cat "$f")
      rm -f "$f"
      kill "$pid" 2>/dev/null || continue
      # The daemon stops its worker first: wait until it is really gone.
      for _ in $(seq 50); do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
      echo "stopped $pid"
    done

# --- the installed service ---------------------------------------------------------------------------------------

# Follow the real daemon's log
logs:
    journalctl --user -u sigmaos-findd -f

# Restart the real daemon (after `just install`)
restart:
    systemctl --user restart sigmaos-findd
