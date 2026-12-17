<p align="center">
  <img src="assets/icon.png" width="96" alt="Ícone do Compressor de PDF">
</p>

<h1 align="center">Compressor de PDF</h1>

<p align="center">
  Reduz PDFs para <b>menos de 10 MB</b>, com o mínimo de perda visível.<br>
  App nativo para Windows, feito em Rust.
</p>

---

## Como usar

1. Instale com o `CompressorPDF-Setup.exe` (não pede administrador).
2. Arraste um ou mais PDFs para a janela, clique para escolher ou solte os arquivos sobre o ícone do programa.
3. O resultado é salvo ao lado do original como `nome_comprimido.pdf`.

Se o arquivo não puder ficar abaixo de **9,99 MB**, o compressor mostra um erro e **não salva nada**.

## Como funciona

1. **Sem perda:** reescreve os content streams das páginas (comum em texto convertido em curvas) para ocupar menos espaço sem mudar o desenho.
2. **Imagens:** recomprime as imagens em JPEG, tentando níveis cada vez mais agressivos até o arquivo caber no limite:

   | Lado máximo | Qualidade JPEG |
   |---:|---:|
   | 2400 px | 75 |
   | 1800 px | 65 |
   | 1400 px | 55 |
   | 1100 px | 45 |
   | 850 px | 35 |
   | 650 px | 28 |
   | 500 px | 25 |
   | 400 px | 22 |
   | 300 px | 20 |

   Para no primeiro nível que deixa o arquivo abaixo do limite.
3. **Nunca piora:** se o resultado ficar maior que o original, o original é mantido.

### Limitações

- PDFs protegidos por senha não são suportados.
- Só imagens em escala de cinza ou RGB de 8 bits (JPEG, Flate, LZW ou RunLength) são recomprimidas. CMYK, indexadas, máscaras de bits (`ImageMask`), imagens com `Decode` e formatos como JPEG 2000 ficam como estão.
- O limite usa MB binário (9,99 × 1024 × 1024 bytes), como a interface exibe.

## Compilando

Requisitos: Rust (edition 2024), o alvo `x86_64-pc-windows-gnu`, MinGW-w64 (`x86_64-w64-mingw32-windres`) e NSIS (`makensis`).

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
makensis installer.nsi   # gera CompressorPDF-Setup.exe
```

### Testes

```sh
cargo test --release --target x86_64-pc-windows-gnu
```

No WSL, os testes rodam pelo `.exe` do Windows. Para testar com um PDF real:

```sh
PDF_IN=entrada.pdf PDF_OUT=saida.pdf WSLENV=PDF_IN/p:PDF_OUT/p \
  cargo test --release --target x86_64-pc-windows-gnu -- --ignored real_pdf --nocapture
```

## Estrutura

| Arquivo | Conteúdo |
|---|---|
| `src/main.rs` | Interface (egui) e fila de arquivos |
| `src/compress.rs` | Níveis de compressão e recodificação de imagens |
| `src/content.rs` | Otimizações sem perda de content streams |
| `build.rs` | Embute o ícone no `.exe` |
| `installer.nsi` | Instalador NSIS |
