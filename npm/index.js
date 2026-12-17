'use strict';
const { spawn } = require('node:child_process');
const path = require('node:path');

/** Tamanho máximo do resultado: 9,99 MB (binário). */
const TARGET = 10_475_274;

const BIN = { 'linux-x64': 'pdfcompress-linux-x64', 'win32-x64': 'pdfcompress-win32-x64.exe' }[
  `${process.platform}-${process.arch}`
];

function run(buffer, timeout) {
  return new Promise((resolve, reject) => {
    const p = spawn(path.join(__dirname, 'bin', BIN), [], { timeout });
    const out = [];
    const err = [];
    p.stdout.on('data', (c) => out.push(c));
    p.stderr.on('data', (c) => err.push(c));
    p.stdin.on('error', () => {}); // processo morreu antes de ler tudo: o erro vem no 'close'
    p.on('error', reject);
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
  if (!BIN) return Promise.reject(new Error(`Plataforma não suportada: ${process.platform}-${process.arch}`));
  if (!(buffer instanceof Uint8Array)) return Promise.reject(new TypeError('compressPdf espera um Buffer'));
  const job = tail.then(() => run(buffer, timeout));
  tail = job.catch(() => {});
  return job;
}

module.exports = { compressPdf, TARGET };
