//! Lê um PDF da entrada padrão e escreve a versão comprimida na saída padrão.
//! Saída 0: sucesso. Saída 1: PDF inválido ou impossível de reduzir (motivo no stderr).
//! Saída 2: erro de leitura/escrita.
use std::io::{Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut input = Vec::new();
    if let Err(e) = std::io::stdin().lock().read_to_end(&mut input) {
        eprintln!("Erro ao ler a entrada: {e}");
        return ExitCode::from(2);
    }
    match pdfcompress::compress(&input) {
        Ok(out) => match std::io::stdout().lock().write_all(&out) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("Erro ao escrever a saída: {e}");
                ExitCode::from(2)
            }
        },
        Err(motivo) => {
            eprintln!("{motivo}");
            ExitCode::from(1)
        }
    }
}

// O malloc do musl (binário estático do npm) serializa as threads: 10x mais lento em PDFs de muitos vetores.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
