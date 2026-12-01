#!/usr/bin/env bash
# Installs the dependencies on a fresh Debian/Ubuntu machine and builds the
# workspace. Run from the repository root.
set -euo pipefail

sudo apt update
sudo apt install -y build-essential pkg-config libfontconfig1-dev cmake m4

# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
. "$HOME/.cargo/env"

# Nightly toolchain, and the RISC-V target the guest programs compile to
rustup default nightly
rustup target add riscv32i-unknown-none-elf

# Build (the default backend needs AVX2 and FMA)
RUSTFLAGS="-C target-feature=+avx2,+fma" cargo build --release
