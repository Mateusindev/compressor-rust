#!/bin/sh
# Compila a CLI para as plataformas do pacote e copia para npm/bin/.
set -e
cd "$(dirname "$0")/.."
cargo build --release --no-default-features --bin pdfcompress-cli --target x86_64-unknown-linux-musl
cargo build --release --no-default-features --bin pdfcompress-cli --target x86_64-pc-windows-gnu
mkdir -p npm/bin
cp target/x86_64-unknown-linux-musl/release/pdfcompress-cli npm/bin/pdfcompress-linux-x64
cp target/x86_64-pc-windows-gnu/release/pdfcompress-cli.exe npm/bin/pdfcompress-win32-x64.exe
