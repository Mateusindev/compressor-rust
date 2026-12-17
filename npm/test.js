// Teste mínimo: PDF válido volta como PDF; entrada inválida rejeita com mensagem.
const assert = require('node:assert');
const { compressPdf, TARGET } = require('.');

const pdf = Buffer.from(
  '%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n' +
    '3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 10 10]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n'
);
// Páginas com blocos de glifos `1 0 0 1 x y cm ... f Q` em grade de 0,16 (como texto exportado em curvas).
function vectorPdf(pages, bytesPerPage) {
  const zlib = require('node:zlib');
  let seed = 1;
  const rnd = (n) => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
  const c = () => (rnd(60) * 0.16).toFixed(2);
  const objs = ['<</Type/Catalog/Pages 2 0 R>>', ''];
  for (let p = 0; p < pages; p++) {
    let s = '0 0 0 rg\n';
    while (s.length < bytesPerPage) {
      s += `q\n1 0 0 1 ${rnd(500)}.${rnd(100)} ${rnd(800)}.${rnd(100)} cm\n0 0 m\n`;
      for (let k = 0; k < 8; k++) s += `${c()} ${c()} ${c()} ${c()} ${c()} ${c()} c\n`;
      s += 'h\nf\nQ\n';
    }
    const z = zlib.deflateSync(s);
    objs.push(Buffer.concat([Buffer.from(`<</Length ${z.length}/Filter/FlateDecode>>stream\n`), z, Buffer.from('\nendstream')]));
    objs.push(`<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Contents ${objs.length} 0 R>>`);
  }
  const kids = objs.map((_, i) => i + 1).filter((id) => id > 2 && id % 2 === 0);
  objs[1] = `<</Type/Pages/Kids[${kids.map((id) => id + ' 0 R').join(' ')}]/Count ${pages}>>`;
  const parts = [Buffer.from('%PDF-1.4\n')];
  let len = parts[0].length;
  let xref = `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n`;
  objs.forEach((o, i) => {
    xref += String(len).padStart(10, '0') + ' 00000 n \n';
    const b = Buffer.concat([Buffer.from(`${i + 1} 0 obj\n`), Buffer.from(o), Buffer.from('\nendobj\n')]);
    parts.push(b);
    len += b.length;
  });
  parts.push(Buffer.from(`${xref}trailer<</Size ${objs.length + 1}/Root 1 0 R>>\nstartxref\n${len}\n%%EOF\n`));
  return Buffer.concat(parts);
}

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

  // PDF só de vetores (texto em curvas, sem fotos): já levou 15 s no binário musl.
  const vec = vectorPdf(30, 1 << 20);
  const t0 = Date.now();
  const v = await compressPdf(vec);
  const ms = Date.now() - t0;
  assert.ok(v.length <= vec.length && v.subarray(0, 5).toString() === '%PDF-');
  assert.ok(ms < 3000, `PDF vetorial levou ${ms} ms`);
  console.log('ok');
})();
