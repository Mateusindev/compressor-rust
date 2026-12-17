//! Otimizações sem perda em content streams de página (texto convertido em curvas).
//! Trabalha linha a linha; qualquer coisa fora do padrão esperado fica intacta.

/// Números são lidos como ponto fixo com 4 casas decimais.
const SCALE: i64 = 10_000;
const PATH_OPS: &[&[u8]] = &[b"m", b"l", b"c", b"v", b"y", b"re"];
/// Só preenchimento/recorte: operadores de traço (S, s, B, b...) usam a largura de linha,
/// que também seria escalada pelo novo `cm`.
const FILL_OPS: &[&[u8]] = &[b"h", b"f", b"f*", b"F", b"n", b"W", b"W*"];
/// Operadores que mudam ou dependem do estado de cor de preenchimento.
const COLOR_OPS: &[&[u8]] = &[b"q", b"Q", b"rg", b"g", b"k", b"cs", b"sc", b"scn"];

fn toks(line: &[u8]) -> Vec<&[u8]> {
    line.split(|c| c.is_ascii_whitespace())
        .filter(|t| !t.is_empty())
        .collect()
}

fn parse_fixed(t: &[u8]) -> Option<i64> {
    let (neg, t) = match t.first()? {
        b'-' => (true, &t[1..]),
        b'+' => (false, &t[1..]),
        _ => (false, t),
    };
    let (int, frac) = match t.iter().position(|&c| c == b'.') {
        Some(p) => (&t[..p], &t[p + 1..]),
        None => (t, &[][..]),
    };
    if (int.is_empty() && frac.is_empty()) || int.len() > 12 || frac.len() > 4 {
        return None;
    }
    if !int.iter().chain(frac).all(u8::is_ascii_digit) {
        return None;
    }
    let mut v = int.iter().fold(0i64, |v, c| v * 10 + (c - b'0') as i64);
    for i in 0..4 {
        v = v * 10 + frac.get(i).map_or(0, |c| (c - b'0') as i64);
    }
    Some(if neg { -v } else { v })
}

fn fmt_fixed(v: i64) -> String {
    let s = format!(
        "{}{}.{:04}",
        if v < 0 { "-" } else { "" },
        v.abs() / SCALE,
        v.abs() % SCALE
    );
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Escreve um inteiro em decimal; bem mais rápido que format!/write! (milhões de números por página).
fn push_int(out: &mut Vec<u8>, v: i64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    let mut u = v.unsigned_abs();
    loop {
        i -= 1;
        buf[i] = b'0' + (u % 10) as u8;
        u /= 10;
        if u == 0 {
            break;
        }
    }
    if v < 0 {
        out.push(b'-');
    }
    out.extend_from_slice(&buf[i..]);
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

pub fn has_inline_image(content: &[u8]) -> bool {
    content
        .split(|&c| c == b'\n')
        .any(|l| l.split(|c| c.is_ascii_whitespace()).any(|t| t == b"BI"))
}

/// Transformação A: `1 0 0 1 X Y cm` + linhas de path até `Q` vira `g 0 0 g X Y cm`
/// com coordenadas inteiras (divididas pela grade g). Sem perda: mesmos pontos finais.
/// A grade é a mesma no stream todo (MDC de todos os blocos): glifos iguais viram
/// texto igual, o que o Deflate comprime melhor.
pub fn regrid(content: &[u8]) -> Vec<u8> {
    let lines: Vec<&[u8]> = content.split(|&c| c == b'\n').collect();
    let mut blocks = Vec::new();
    let mut g = 0i64;
    let mut i = 0;
    while i < lines.len() {
        match parse_block(&lines[i..]) {
            Some(b) => {
                g = gcd(g, b.grid);
                i += b.lines;
                blocks.push((i - b.lines, b));
            }
            None => i += 1,
        }
    }
    // g == SCALE: coordenadas já inteiras, nada a ganhar.
    if blocks.is_empty() || g == SCALE {
        return content.to_vec();
    }
    let gs = fmt_fixed(g);
    let mut out = Vec::with_capacity(content.len());
    let mut next = 0;
    for (start, b) in blocks {
        for l in &lines[next..start] {
            out.extend_from_slice(l);
            out.push(b'\n');
        }
        out.extend_from_slice(format!("{gs} 0 0 {gs} ").as_bytes());
        out.extend_from_slice(b.x);
        out.push(b' ');
        out.extend_from_slice(b.y);
        out.extend_from_slice(b" cm\n");
        let mut nums = b.nums.iter();
        for (count, op) in b.body {
            for n in nums.by_ref().take(count) {
                push_int(&mut out, n / g);
                out.push(b' ');
            }
            out.extend_from_slice(op);
            out.push(b'\n');
        }
        next = start + b.lines;
    }
    for l in &lines[next..] {
        out.extend_from_slice(l);
        out.push(b'\n');
    }
    out.pop(); // o último pedaço do split não tinha '\n'
    out
}

struct Block<'a> {
    /// Linhas consumidas: o `cm` e o corpo, sem o `Q`.
    lines: usize,
    x: &'a [u8],
    y: &'a [u8],
    /// (quantidade de números da linha, operador); números em `nums`, em ordem.
    body: Vec<(usize, &'a [u8])>,
    nums: Vec<i64>,
    grid: i64,
}

/// Reconhece um bloco elegível começando em `lines[0]`.
fn parse_block<'a>(lines: &[&'a [u8]]) -> Option<Block<'a>> {
    let cm = toks(lines[0]);
    if cm.len() != 7 || cm[..4] != [b"1".as_slice(), b"0", b"0", b"1"] || cm[6] != b"cm" {
        return None;
    }
    let mut body = Vec::new();
    let mut all = Vec::new();
    let mut g = 0i64;
    for (k, line) in lines.iter().enumerate().skip(1) {
        let t = toks(line);
        if t == [b"Q".as_slice()] {
            if body.is_empty() || g == 0 {
                return None;
            }
            return Some(Block {
                lines: k,
                x: cm[4],
                y: cm[5],
                body,
                nums: all,
                grid: g,
            });
        }
        let (op, nums) = t.split_last()?;
        if nums.is_empty() && FILL_OPS.contains(op) {
            body.push((0, *op));
            continue;
        }
        if nums.is_empty() || !PATH_OPS.contains(op) {
            return None;
        }
        for n in nums {
            let x = parse_fixed(n)?;
            g = gcd(g, x.abs());
            all.push(x);
        }
        body.push((nums.len(), *op));
    }
    None
}

/// Estado de cor de preenchimento de uma página; atravessa os content streams dela.
pub struct FillState {
    cur: Option<[i64; 3]>,
    stack: Vec<Option<[i64; 3]>>,
    /// Algo fora do padrão: para de remover até o fim da página.
    pub poisoned: bool,
}

impl Default for FillState {
    fn default() -> Self {
        // Cor inicial de preenchimento do PDF: preto.
        FillState {
            cur: Some([0; 3]),
            stack: Vec::new(),
            poisoned: false,
        }
    }
}

/// Transformação B: remove `r g b rg` que repete a cor atual.
pub fn drop_redundant_fill(content: &[u8], st: &mut FillState) -> Vec<u8> {
    let mut out = Vec::with_capacity(content.len());
    for line in content.split(|&c| c == b'\n') {
        let t = toks(line);
        match t.as_slice() {
            [op] if *op == b"q" => st.stack.push(st.cur),
            [op] if *op == b"Q" => st.cur = st.stack.pop().flatten(),
            [r, g, b, op] if *op == b"rg" => {
                let c = (|| Some([parse_fixed(r)?, parse_fixed(g)?, parse_fixed(b)?]))();
                if !st.poisoned && c.is_some() && c == st.cur {
                    continue;
                }
                st.cur = c;
            }
            [.., op]
                if [b"g".as_slice(), b"k", b"cs", b"sc", b"scn"].contains(op)
                    && !t[..t.len() - 1].iter().any(|x| COLOR_OPS.contains(x)) =>
            {
                st.cur = None
            }
            _ if t.iter().any(|x| COLOR_OPS.contains(x)) => st.poisoned = true,
            _ => {}
        }
        out.extend_from_slice(line);
        out.push(b'\n');
    }
    out.pop();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regrid_block() {
        let i = b"q\n1 0 0 1 5 6 cm\n0 0 m\n0.64 -2.56 l\nh\nf\nQ\n";
        assert_eq!(
            regrid(i),
            b"q\n0.64 0 0 0.64 5 6 cm\n0 0 m\n1 -4 l\nh\nf\nQ\n"
        );
    }

    #[test]
    fn regrid_keeps_unsafe_blocks() {
        let off_grid = b"q\n1 0 0 1 5 6 cm\n0 0 m\n0.10001 -2.56 l\nh\nf\nQ\n";
        assert_eq!(regrid(off_grid), off_grid);
        let width = b"q\n1 0 0 1 5 6 cm\n2 w\n0 0 m\n0.64 -2.56 l\nh\nf\nQ\n";
        assert_eq!(regrid(width), width);
        let stroke = b"q\n1 0 0 1 5 6 cm\n0 0 m\n0.64 -2.56 l\nS\nQ\n";
        assert_eq!(regrid(stroke), stroke);
        let ints = b"q\n1 0 0 1 5 6 cm\n0 0 m\n1 -2 l\nf\nQ\n";
        assert_eq!(regrid(ints), ints);
    }

    #[test]
    fn regrid_shared_grid() {
        let i = b"1 0 0 1 1 2 cm\n0.64 0 m\nf\nQ\n1 0 0 1 1 2 cm\n0.16 0 m\nf\nQ";
        assert_eq!(
            regrid(i),
            b"0.16 0 0 0.16 1 2 cm\n4 0 m\nf\nQ\n0.16 0 0 0.16 1 2 cm\n1 0 m\nf\nQ"
        );
    }

    #[test]
    fn regrid_grid_from_block() {
        let i = b"1 0 0 1 1 2 cm\n0.1 0.3 m\nf\nQ";
        assert_eq!(regrid(i), b"0.1 0 0 0.1 1 2 cm\n1 3 m\nf\nQ");
    }

    #[test]
    fn drops_redundant_fill() {
        let i = b"1 0 0 rg\nq\n1 0 0 rg\nf\nQ\nq\n0 1 0 rg\nQ\n1 0 0 rg\n";
        assert_eq!(
            drop_redundant_fill(i, &mut FillState::default()),
            b"1 0 0 rg\nq\nf\nQ\nq\n0 1 0 rg\nQ\n"
        );
        let i = b"q\n0 0 0 rg\nQ\n";
        assert_eq!(drop_redundant_fill(i, &mut FillState::default()), b"q\nQ\n");
        let i = b"0.5 g\nq\n0 0 0 rg\nQ\n";
        assert_eq!(drop_redundant_fill(i, &mut FillState::default()), i);
        // Vários operadores numa linha: para de remover.
        let i = b"q 1 0 0 rg\n1 0 0 rg\n";
        assert_eq!(drop_redundant_fill(i, &mut FillState::default()), i);
    }
}
