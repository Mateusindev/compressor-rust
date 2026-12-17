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
- Memória: um PDF de 35 MB com 6 imagens de 2500×2500 px usou ~900 MB durante a compressão. Dimensione o limite do container.

Como funciona e código-fonte: https://github.com/Mateusindev/compressor-rust
