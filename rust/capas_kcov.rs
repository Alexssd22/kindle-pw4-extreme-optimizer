//! Decodificador de capas binárias `Y4` (`.kcov`), protetor de tela *Display Cover* 3×
//! e inversão de pixels vetorizada (auto-vetorização ARM NEON `vmvn.i8`).

use crate::epdc_fb::{DispositivoEpdcFb, ModoWaveformEpdc, MxcfbRect};
use crate::tipografia::{desenhar_texto_utf8_y8, preencher_retangulo_y8};
use crate::ui_moderna::{
    desenhar_cartao_aero_y8, desenhar_degrade_arredondado_y8, desenhar_texto_centralizado_y8,
};

/// Hash FNV-1a 64-bit determinístico para mapear o nome do arquivo à capa `.kcov` em RAM.
pub fn fnv1a64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Decodifica um buffer `.kcov` (4-bit Y4 empacotado, 2 pixels por byte) direto para `Y8`.
#[allow(clippy::too_many_arguments)]
pub fn desenhar_capa_kcov_bytes(
    bytes: &[u8],
    dst: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x0: usize,
    y0: usize,
    max_w: usize,
    max_h: usize,
) -> bool {
    if bytes.len() < 8 || &bytes[0..4] != b"KCOV" {
        return false;
    }
    let cw = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    let ch = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let payload = &bytes[8..];
    let esperado = (cw * ch) / 2;
    if cw == 0 || ch == 0 || payload.len() < esperado {
        return false;
    }

    let draw_w = cw.min(max_w).min(fb_w.saturating_sub(x0));
    let draw_h = ch.min(max_h).min(fb_h.saturating_sub(y0));
    let row_packed_len = cw / 2;

    for y in 0..draw_h {
        let src_row = &payload[y * row_packed_len..(y + 1) * row_packed_len];
        let dst_row = &mut dst[(y0 + y) * fb_w + x0..(y0 + y) * fb_w + x0 + draw_w];
        let pairs = draw_w / 2;
        for px in 0..pairs {
            let b = src_row[px];
            let hi = b & 0xF0;
            let lo = b & 0x0F;
            dst_row[px * 2] = hi | (hi >> 4);
            dst_row[px * 2 + 1] = (lo << 4) | lo;
        }
    }
    true
}

/// Desenha capa sintética limpa quando o livro ainda não possui arquivo `.kcov` pré-renderizado.
#[allow(clippy::too_many_arguments)]
pub fn desenhar_capa_fallback(
    dst: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    titulo: &str,
    formato: &str,
) {
    preencher_retangulo_y8(dst, fb_w, fb_h, x0, y0, w, h, 0xEE);
    preencher_retangulo_y8(dst, fb_w, fb_h, x0, y0, w, 46, 0x22);
    desenhar_texto_utf8_y8(dst, fb_w, fb_h, x0 + 16, y0 + 12, &formato.to_uppercase(), 3, 0xFF);
    let t1 = truncar_utf8(titulo, 16);
    desenhar_texto_utf8_y8(dst, fb_w, fb_h, x0 + 14, y0 + 80, &t1, 2, 0x00);
}

/// Trunca string UTF-8 em `max_chars` caracteres adicionando `..`.
pub fn truncar_utf8(s: &str, max_chars: usize) -> String {
    let total = s.chars().count();
    if total <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(2)).collect();
    out.push_str("..");
    out
}

/// Reutiliza `buffer_y8` pré-alocado para desenhar o protetor de tela (Display Cover 3× ou cartão Aero).
pub fn desenhar_tela_repouso_no_buffer(
    fb: &mut DispositivoEpdcFb,
    tela_repouso: &mut [u8],
    w: usize,
    h: usize,
    capa_kcov: Option<&[u8]>,
) {
    tela_repouso.fill(0xFF);
    let mut mostrou_capa = false;
    if let Some(bytes) = capa_kcov {
        if bytes.len() >= 8 && &bytes[0..4] == b"KCOV" {
            let cw = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
            let ch = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
            let payload = &bytes[8..];
            let escala = 3usize;
            if cw > 0
                && ch > 0
                && payload.len() >= (cw * ch) / 2
                && cw * escala <= w
                && ch * escala <= h - 120
            {
                let ox = (w - cw * escala) / 2;
                let oy = (h - 90 - ch * escala) / 2;
                let row_packed = cw / 2;
                for y in 0..ch {
                    let srow = &payload[y * row_packed..(y + 1) * row_packed];
                    for dy in 0..escala {
                        let drow = &mut tela_repouso[(oy + y * escala + dy) * w + ox..];
                        for px in 0..(cw / 2) {
                            let b = srow[px];
                            let p0 = (b & 0xF0) | ((b & 0xF0) >> 4);
                            let p1 = ((b & 0x0F) << 4) | (b & 0x0F);
                            let base = px * 2 * escala;
                            drow[base] = p0;
                            drow[base + 1] = p0;
                            drow[base + 2] = p0;
                            drow[base + 3] = p1;
                            drow[base + 4] = p1;
                            drow[base + 5] = p1;
                        }
                    }
                }
                desenhar_texto_centralizado_y8(
                    tela_repouso,
                    w,
                    h,
                    40,
                    h - 82,
                    w - 80,
                    48,
                    "Em repouso - Abra a capa ou aperte Power",
                    2,
                    0x33,
                );
                mostrou_capa = true;
            }
        }
    }
    if !mostrou_capa {
        desenhar_degrade_arredondado_y8(tela_repouso, w, h, 0, 0, w, h, 0, 0xFA, 0xE6);
        desenhar_cartao_aero_y8(
            tela_repouso,
            w,
            h,
            80,
            h / 2 - 120,
            w - 160,
            240,
            28,
            0xFF,
            0xEC,
            0x22,
        );
        desenhar_texto_centralizado_y8(
            tela_repouso,
            w,
            h,
            100,
            h / 2 - 80,
            w - 200,
            60,
            "KINDLE EM REPOUSO",
            3,
            0x00,
        );
        desenhar_texto_centralizado_y8(
            tela_repouso,
            w,
            h,
            100,
            h / 2 + 10,
            w - 200,
            50,
            "Abra a capa ou aperte Power para acordar",
            2,
            0x33,
        );
    }

    let _ = fb.apresentar_regiao_y8(
        tela_repouso,
        MxcfbRect::tela_inteira(w as u32, h as u32),
        ModoWaveformEpdc::Gc16PaginaCompleta,
        true,
    );
}

/// Inversão vetorizada de 16 em 16 bytes (permite auto-vetorização ARM NEON `vmvn.i8 q0, q0`).
#[inline]
pub fn inverter_buffer_y8(buf: &mut [u8]) {
    let mut chunks = buf.chunks_exact_mut(16);
    for c in &mut chunks {
        for b in c.iter_mut() {
            *b = !*b;
        }
    }
    for b in chunks.into_remainder() {
        *b = !*b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a_deterministico_e_inversao_neon_simetrica() {
        assert_eq!(fnv1a64("livro.pdf"), fnv1a64("livro.pdf"));
        assert_ne!(fnv1a64("livro.pdf"), fnv1a64("outro.pdf"));

        let mut buf = vec![0x00u8, 0x55, 0xAA, 0xFF, 0x12, 0x34];
        let orig = buf.clone();
        inverter_buffer_y8(&mut buf);
        assert_eq!(buf[0], 0xFF);
        inverter_buffer_y8(&mut buf);
        assert_eq!(buf, orig);
    }
}
