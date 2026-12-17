use fast_image_resize::images::Image;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageFormat};
use lopdf::{Document, Object, ObjectId, SaveOptions, Stream};
use rayon::prelude::*;
use std::collections::HashMap;

use crate::content;

/// Tamanho máximo aceito: 9,99 MB (em MiB, como a interface exibe).
pub const TARGET: usize = 10_475_274;

/// Níveis tentados em ordem: (lado máximo da imagem em px, qualidade JPEG).
/// Para no primeiro que deixa o arquivo <= TARGET.
const LEVELS: &[(u32, u8)] = &[
    (2400, 75),
    (1800, 65),
    (1400, 55),
    (1100, 45),
    (850, 35),
    (650, 28),
    (500, 25),
    (400, 22),
    (300, 20),
];

/// Ignora imagens pequenas: ganho irrelevante.
const MIN_PIXELS: u64 = 64 * 64;

pub fn compress(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut base = Document::load_mem(input).map_err(|e| format!("PDF inválido: {e}"))?;
    if base.is_encrypted() {
        return Err("PDF protegido por senha não é suportado".into());
    }
    optimize_contents(&mut base);
    let mut best: Option<Vec<u8>> = None;
    for &(max_side, quality) in LEVELS {
        let out = build(&base, max_side, quality)?;
        let done = out.len() <= TARGET;
        if best.as_ref().is_none_or(|b| out.len() < b.len()) {
            best = Some(out);
        }
        if done {
            break;
        }
    }
    let best = best.unwrap();
    // Nunca devolve arquivo maior que o original.
    let best = if best.len() < input.len() {
        best
    } else {
        input.to_vec()
    };
    if best.len() > TARGET {
        return Err(format!(
            "Não foi possível ficar abaixo de 10 MB (mínimo obtido: {}). Nada foi salvo.",
            crate::mb(best.len() as u64)
        ));
    }
    Ok(best)
}

/// Otimiza sem perda os content streams das páginas (ver content.rs), em paralelo por página.
fn optimize_contents(doc: &mut Document) {
    let pages: Vec<Vec<ObjectId>> = doc
        .get_pages()
        .values()
        .map(|&p| doc.get_page_contents(p))
        .collect();
    let mut refs: HashMap<ObjectId, usize> = HashMap::new();
    for id in pages.iter().flatten() {
        *refs.entry(*id).or_default() += 1;
    }
    let base = &*doc;
    let replaced: Vec<(ObjectId, Stream)> = pages
        .par_iter()
        .flat_map_iter(|ids| {
            let mut fill = content::FillState::default();
            // Stream compartilhado entre páginas: o estado de cor não é único.
            fill.poisoned = ids.iter().any(|id| refs[id] > 1);
            let mut out = Vec::new();
            for id in ids {
                let Some(s) = base.get_object(*id).ok().and_then(|o| o.as_stream().ok()) else {
                    fill.poisoned = true;
                    continue;
                };
                let Ok(plain) = s.get_plain_content_with_limit(512 << 20) else {
                    fill.poisoned = true;
                    continue;
                };
                if content::has_inline_image(&plain) {
                    fill.poisoned = true;
                    continue;
                }
                let new = content::drop_redundant_fill(&content::regrid(&plain), &mut fill);
                if new != plain {
                    let mut ns = s.clone();
                    // Nível 8: com zlib-rs fica do tamanho do 9 (às vezes menor) e ~40% mais rápido.
                    let mut e =
                        flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(8));
                    let Ok(z) = std::io::Write::write_all(&mut e, &new).and_then(|_| e.finish())
                    else {
                        continue;
                    };
                    ns.dict.remove(b"DecodeParms");
                    ns.dict.set("Filter", "FlateDecode");
                    ns.set_content(z);
                    ns.allows_compression = false;
                    out.push((*id, ns));
                }
            }
            out
        })
        .collect();
    for (id, s) in replaced {
        doc.objects.insert(id, Object::Stream(s));
    }
}

fn build(base: &Document, max_side: u32, quality: u8) -> Result<Vec<u8>, String> {
    let mut doc = base.clone();
    let replaced: Vec<(ObjectId, Stream)> = base
        .objects
        .par_iter()
        .filter_map(|(id, obj)| match obj {
            Object::Stream(s) => recompress_image(base, s, max_side, quality).map(|n| (*id, n)),
            _ => None,
        })
        .collect();
    for (id, s) in replaced {
        doc.objects.insert(id, Object::Stream(s));
    }
    doc.prune_objects();
    doc.compress();
    let mut out = Vec::new();
    let opts = SaveOptions::builder()
        .use_object_streams(true)
        .use_xref_streams(true)
        .compression_level(9)
        .build();
    doc.save_with_options(&mut out, opts)
        .map_err(|e| format!("Erro ao salvar: {e}"))?;
    Ok(out)
}

fn name<'a>(doc: &'a Document, o: &'a Object) -> Option<&'a [u8]> {
    doc.dereference(o).ok()?.1.as_name().ok()
}

/// Número de componentes de cor (1 ou 3) se o espaço de cor for seguro de recodificar.
fn components(doc: &Document, cs: &Object) -> Option<u8> {
    if let Some(n) = name(doc, cs) {
        return match n {
            b"DeviceGray" | b"CalGray" => Some(1),
            b"DeviceRGB" | b"CalRGB" => Some(3),
            _ => None, // CMYK, Indexed, etc.: deixa como está
        };
    }
    let arr = doc.dereference(cs).ok()?.1.as_array().ok()?;
    match name(doc, arr.first()?)? {
        b"ICCBased" => {
            let s = doc.dereference(arr.get(1)?).ok()?.1.as_stream().ok()?;
            match s.dict.get(b"N").ok()?.as_i64().ok()? {
                1 => Some(1),
                3 => Some(3),
                _ => None,
            }
        }
        b"CalGray" => Some(1),
        b"CalRGB" => Some(3),
        _ => None,
    }
}

fn recompress_image(doc: &Document, s: &Stream, max_side: u32, quality: u8) -> Option<Stream> {
    let d = &s.dict;
    if name(doc, d.get(b"Subtype").ok()?)? != b"Image"
        || d.get(b"ImageMask")
            .and_then(Object::as_bool)
            .unwrap_or(false)
        || d.has(b"Decode")
    {
        return None;
    }
    let w = d.get(b"Width").ok()?.as_i64().ok()? as u32;
    let h = d.get(b"Height").ok()?.as_i64().ok()? as u32;
    if (w as u64) * (h as u64) < MIN_PIXELS {
        return None;
    }
    // SMask não tem ColorSpace: é sempre cinza.
    let comps = match d.get(b"ColorSpace") {
        Ok(cs) => components(doc, cs)?,
        Err(_) => 1,
    };
    let filters = s.filters().unwrap_or_default();
    // Pixels crus (1 ou 3 bytes por pixel), sem cópias intermediárias.
    let raw = if filters == [b"DCTDecode".as_slice()] {
        let img = image::load_from_memory_with_format(&s.content, ImageFormat::Jpeg).ok()?;
        if (img.width(), img.height()) != (w, h) {
            return None;
        }
        // into_*8 não copia quando o JPEG já está no formato certo.
        if comps == 1 {
            img.into_luma8().into_raw()
        } else {
            img.into_rgb8().into_raw()
        }
    } else {
        let lossless_only = filters
            .iter()
            .all(|f| matches!(*f, b"FlateDecode" | b"LZWDecode" | b"RunLengthDecode"));
        if !lossless_only || d.get(b"BitsPerComponent").ok()?.as_i64().ok()? != 8 {
            return None;
        }
        let len = w as usize * h as usize * comps as usize;
        let mut raw = if filters.is_empty() {
            s.content.clone()
        } else {
            s.decompressed_content_with_limit(len + 4096).ok()?
        };
        if raw.len() < len {
            return None;
        }
        raw.truncate(len);
        raw
    };
    let pixel = if comps == 1 {
        PixelType::U8
    } else {
        PixelType::U8x3
    };
    let (raw, nw, nh) = if w.max(h) > max_side {
        let scale = max_side as f64 / w.max(h) as f64;
        let nw = ((w as f64 * scale).round() as u32).max(1);
        let nh = ((h as f64 * scale).round() as u32).max(1);
        let src = Image::from_vec_u8(w, h, raw, pixel).ok()?;
        let mut dst = Image::new(nw, nh, pixel);
        // Bilinear (= Triangle): bem mais rápido que Lanczos e suficiente para reduzir.
        let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear));
        Resizer::new().resize(&src, &mut dst, &opts).ok()?;
        drop(src);
        (dst.into_vec(), nw, nh)
    } else {
        (raw, w, h)
    };
    let color = if comps == 1 {
        ExtendedColorType::L8
    } else {
        ExtendedColorType::Rgb8
    };
    let mut jpg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpg, quality)
        .encode(&raw, nw, nh, color)
        .ok()?;
    drop(raw);
    if jpg.len() >= s.content.len() {
        return None;
    }
    let mut out = Stream::new(d.clone(), Vec::new());
    out.dict.remove(b"DecodeParms");
    out.dict.set("Filter", "DCTDecode");
    out.dict.set("Width", nw as i64);
    out.dict.set("Height", nh as i64);
    out.dict.set("BitsPerComponent", 8);
    out.set_content(jpg);
    out.allows_compression = false;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Object, dictionary};

    #[test]
    fn shrinks_pdf_with_big_image() {
        let (w, h) = (3000u32, 3000u32);
        // Ruído: não comprime bem com Flate, simula foto escaneada.
        let pixels: Vec<u8> = (0..w * h * 3)
            .map(|i| (i.wrapping_mul(2654435761) >> 13) as u8)
            .collect();
        let mut doc = Document::with_version("1.5");
        let img = doc.add_object(Stream::new(
            dictionary! {"Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64,
                "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8},
            pixels,
        ));
        let content = doc.add_object(Stream::new(
            dictionary! {},
            b"q 595 0 0 842 0 0 cm /Im0 Do Q".to_vec(),
        ));
        let pages = doc.new_object_id();
        let page = doc.add_object(
            dictionary! {"Type" => "Page", "Parent" => pages, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! {"XObject" => dictionary! {"Im0" => img}}},
        );
        doc.objects.insert(
            pages,
            Object::Dictionary(
                dictionary! {"Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1},
            ),
        );
        let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages});
        doc.trailer.set("Root", catalog);
        let mut input = Vec::new();
        doc.save_to(&mut input).unwrap();

        let out = compress(&input).unwrap();
        assert!(
            out.len() < input.len() / 4,
            "{} -> {}",
            input.len(),
            out.len()
        );
        assert!(out.len() <= TARGET);
        let re = Document::load_mem(&out).unwrap();
        assert_eq!(re.get_pages().len(), 1);
    }

    #[test]
    fn refuses_output_over_target() {
        // Stream sem imagem e incompressível: nenhum nível consegue reduzir.
        let mut x = 0x9E3779B97F4A7C15u64;
        let noise: Vec<u8> = (0..TARGET + (1 << 20))
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect();
        let mut doc = Document::with_version("1.5");
        let blob = doc.add_object(Stream::new(dictionary! {}, noise));
        let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Blob" => blob});
        doc.trailer.set("Root", catalog);
        let mut input = Vec::new();
        doc.save_to(&mut input).unwrap();
        assert!(compress(&input).is_err());
    }
}

/// Roda num PDF real: PDF_IN=... PDF_OUT=... cargo test --release -- --ignored real_pdf
#[test]
#[ignore]
fn real_pdf() {
    let input = std::fs::read(std::env::var("PDF_IN").unwrap()).unwrap();
    let t = std::time::Instant::now();
    let out = compress(&input).unwrap();
    eprintln!(
        "{} -> {} bytes em {:.2}s",
        input.len(),
        out.len(),
        t.elapsed().as_secs_f32()
    );
    std::fs::write(std::env::var("PDF_OUT").unwrap(), out).unwrap();
}
