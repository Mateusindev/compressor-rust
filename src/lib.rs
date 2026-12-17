//! Comprime PDFs para caber em [`TARGET`] bytes (9,99 MB).
//!
//! ```no_run
//! let pdf = std::fs::read("entrada.pdf").unwrap();
//! match pdfcompress::compress(&pdf) {
//!     Ok(menor) => std::fs::write("saida.pdf", menor).unwrap(),
//!     Err(motivo) => eprintln!("{motivo}"),
//! }
//! ```

mod compress;
mod content;

pub use compress::{TARGET, compress};

/// Formata bytes como "9,99 MB" (MB binário, como `TARGET`).
pub fn mb(b: u64) -> String {
    format!("{:.2} MB", b as f64 / (1024.0 * 1024.0)).replace('.', ",")
}
