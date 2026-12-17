# @mateusinbessa/pdfcompress

Comprime PDFs para **menos de 10 MB** (limite: 9,99 MB). O binário em Rust já vem no pacote: não precisa de Rust, Ghostscript nem outra dependência.

Plataformas: Linux x64 (glibc ou Alpine/musl, inclusive Docker) e Windows x64. Node 18+.

```sh
npm install @mateusinbessa/pdfcompress
```

```js
const { compressPdf, TARGET } = require('@mateusinbessa/pdfcompress');

// Exemplo com multer (memoryStorage), depois do upload:
if (req.file.mimetype === 'application/pdf' && req.file.size > TARGET) {
  try {
    req.file.buffer = await compressPdf(req.file.buffer);
    req.file.size = req.file.buffer.length;
  } catch (e) {
    return res.status(422).json({ erro: e.message });
  }
}
```

- `compressPdf(buffer, { timeout = 120000 })` devolve um `Buffer` com no máximo `TARGET` bytes, ou rejeita com o motivo (PDF inválido, com senha ou impossível de reduzir).
- Cada compressão roda num processo separado: um PDF malformado não derruba a aplicação.
- Uma compressão por vez (fila interna), porque cada uma já usa todos os núcleos.
- Memória: um PDF de 35 MB com 6 imagens de 2500×2500 px usou ~410 MB com todos os núcleos (0,7 s). Para reduzir, defina `RAYON_NUM_THREADS` (2 threads: ~250 MB, 1,4 s).

## Executável em outro lugar (`PDFCOMPRESS_BIN`)

Por padrão o executável é lido de `node_modules/@mateusinbessa/pdfcompress/bin/`. Se ele não estiver lá, por exemplo num binário `bun build --compile` ou numa imagem distroless sem `node_modules`, aponte a variável `PDFCOMPRESS_BIN` para ele. Ela é lida a cada chamada e também permite usar plataformas que o pacote não traz, desde que você forneça o executável.

```dockerfile
FROM oven/bun:1 AS build
WORKDIR /app
COPY . .
RUN bun install --frozen-lockfile && bun build --compile src/index.ts --outfile api

FROM gcr.io/distroless/cc-debian12
COPY --from=build /app/api /app/api
COPY --from=build /app/node_modules/@mateusinbessa/pdfcompress/bin/pdfcompress-linux-x64 /app/pdfcompress
ENV PDFCOMPRESS_BIN=/app/pdfcompress
ENTRYPOINT ["/app/api"]
```

Se o executável não existir no caminho, `compressPdf` rejeita com `Executável do pdfcompress não encontrado em <caminho>. Defina PDFCOMPRESS_BIN.`

Como funciona e código-fonte: https://github.com/Mateusindev/compressor-rust
