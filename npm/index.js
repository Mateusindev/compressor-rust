'use strict';
const { spawn } = require('node:child_process');
const path = require('node:path');

/** Tamanho máximo do resultado: 9,99 MB (binário). */
const TARGET = 10_475_274;

const BIN = { 'linux-x64': 'pdfcompress-linux-x64', 'win32-x64': 'pdfcompress-win32-x64.exe' }[
  `${process.platform}-${process.arch}`
];

// Lida a cada chamada: em binários `bun build --compile`, __dirname aponta para um FS virtual.
function binPath() {
  return process.env.PDFCOMPRESS_BIN || (BIN && path.join(__dirname, 'bin', BIN));
}

function run(buffer, timeout, bin) {
  return new Promise((resolve, reject) => {
    const p = spawn(bin, [], { timeout });
    const out = [];
    const err = [];
    p.stdout.on('data', (c) => out.push(c));
    p.stderr.on('data', (c) => err.push(c));
    p.stdin.on('error', () => {}); // processo morreu antes de ler tudo: o erro vem no 'close'
    p.on('error', (e) => {
      if (e.code === 'ENOENT') e = new Error(`Executável do pdfcompress não encontrado em ${bin}. Defina PDFCOMPRESS_BIN.`);
      else if (e.code === 'EACCES') e = new Error(`Executável do pdfcompress sem permissão de execução em ${bin}. Defina PDFCOMPRESS_BIN.`);
      reject(e);
    });
    p.on('close', (code, signal) => {
      if (code === 0) return resolve(Buffer.concat(out));
      const msg = Buffer.concat(err).toString().trim();
      reject(new Error(msg || (signal ? `pdfcompress interrompido (${signal})` : `pdfcompress saiu com código ${code}`)));
    });
    p.stdin.end(buffer);
  });
}

// Cada compressão já usa todos os núcleos: uma por vez.
let tail = Promise.resolve();

/**
 * Comprime um PDF para no máximo TARGET bytes.
 * Rejeita com a mensagem do compressor se o PDF for inválido ou não couber.
 */
function compressPdf(buffer, { timeout = 120_000 } = {}) {
  const bin = binPath();
  if (!bin) return Promise.reject(new Error(`Plataforma não suportada: ${process.platform}-${process.arch}. Defina PDFCOMPRESS_BIN.`));
  if (!(buffer instanceof Uint8Array)) return Promise.reject(new TypeError('compressPdf espera um Buffer'));
  const job = tail.then(() => run(buffer, timeout, bin));
  tail = job.catch(() => {});
  return job;
}

module.exports = { compressPdf, TARGET };
