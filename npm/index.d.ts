/** Tamanho máximo do resultado: 9,99 MB (binário). */
export declare const TARGET: number;
/**
 * Comprime um PDF para no máximo TARGET bytes. Uma compressão por vez (fila interna).
 * Rejeita com a mensagem do compressor se o PDF for inválido ou não couber.
 */
export declare function compressPdf(buffer: Uint8Array, options?: { timeout?: number }): Promise<Buffer>;
