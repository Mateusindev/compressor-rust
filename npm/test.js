// Teste mínimo: PDF válido volta como PDF; entrada inválida rejeita com mensagem.
const assert = require('node:assert');
const { compressPdf, TARGET } = require('.');

const pdf = Buffer.from(
  '%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n' +
    '3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 10 10]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n'
);
(async () => {
  const out = await compressPdf(pdf);
  assert.ok(out.length <= TARGET && out.subarray(0, 5).toString() === '%PDF-');
  await assert.rejects(compressPdf(Buffer.from('lixo')), /PDF inválido/);
  await assert.rejects(compressPdf('x'), TypeError);

  const path = require('node:path');
  const real = path.join(__dirname, 'bin', process.platform === 'win32' ? 'pdfcompress-win32-x64.exe' : 'pdfcompress-linux-x64');
  process.env.PDFCOMPRESS_BIN = real;
  assert.strictEqual((await compressPdf(pdf)).subarray(0, 5).toString(), '%PDF-');
  process.env.PDFCOMPRESS_BIN = '/nao/existe/pdfcompress';
  await assert.rejects(compressPdf(pdf), {
    message: 'Executável do pdfcompress não encontrado em /nao/existe/pdfcompress. Defina PDFCOMPRESS_BIN.',
  });
  delete process.env.PDFCOMPRESS_BIN;
  console.log('ok');
})();
