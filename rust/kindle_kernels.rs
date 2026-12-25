//! Micro-kernels de processamento de imagem de alta performance compilados em `opt-level = 3`
//! para ARMv7 Cortex-A9 (`i.MX6SLL` sem instrução de divisão inteira `sdiv`/`udiv`) e x86_64.
//!
//! Otimizações críticas de baixo nível aplicadas:
//! - Zero chamadas `__aeabi_uidiv` nos loops internos (LUT L1 de 256 bytes + divisão por
//!   multiplicação em ponto fixo `>> 16`);
//! - Acesso por fatias de linha (`chunks_exact`) eliminando bounds-checks por pixel.

/// Tabela LUT de 256 bytes (cabe em 8 linhas de cache L1) para limpeza de fundo de papel
/// e quantização direta nos 16 níveis nativos do painel E-Ink Carta (`0x00, 0x11..0xFF`).
const LUT_CARTA_Y8: [u8; 256] = {
    let mut lut = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        lut[i] = if i >= 230 {
            0xFF
        } else if i <= 28 {
            0x00
        } else {
            let n4 = (i * 15 + 127) / 255;
            ((n4 << 4) | n4) as u8
        };
        i += 1;
    }
    lut
};

/// Converte RGB888 para luminância perceptual Luma8 (Rec.709 aproximado em inteiros, zero float).
#[inline]
pub fn rgb_para_luma8(rgb: &[u8], out_luma: &mut [u8]) {
    let n = (rgb.len() / 3).min(out_luma.len());
    for (dst, px) in out_luma[..n].iter_mut().zip(rgb.chunks_exact(3)) {
        let r = px[0] as u32;
        let g = px[1] as u32;
        let b = px[2] as u32;
        *dst = ((54 * r + 183 * g + 19 * b) >> 8) as u8;
    }
}

/// Classifica se a imagem é majoritariamente texto/diagrama/scan (>= 88% pixels nos extremos).
pub fn eh_scan_ou_diagrama(luma: &[u8]) -> bool {
    if luma.is_empty() {
        return false;
    }
    let mut extremos: usize = 0;
    for &p in luma {
        extremos += usize::from(p <= 36 || p >= 220);
    }
    extremos * 100 >= luma.len() * 88
}

/// Limpa fundo de papel escaneado e quantiza para 16 níveis nativos do painel E-Ink Carta.
/// Implementação branchless via LUT L1 desenrolada de 4 em 4 pixels (zero divisões no Cortex-A9).
#[inline]
pub fn limpar_e_quantizar_carta_8bpp(luma: &mut [u8]) {
    let mut chunks = luma.chunks_exact_mut(4);
    for c in &mut chunks {
        c[0] = LUT_CARTA_Y8[c[0] as usize];
        c[1] = LUT_CARTA_Y8[c[1] as usize];
        c[2] = LUT_CARTA_Y8[c[2] as usize];
        c[3] = LUT_CARTA_Y8[c[3] as usize];
    }
    for p in chunks.into_remainder() {
        *p = LUT_CARTA_Y8[*p as usize];
    }
}

/// Empacota imagem Luma8 em formato 4-bit nativo (2 pixels por byte: alto=p0, baixo=p1) para PDF/EPDC.
pub fn empacotar_4bit_carta(luma: &[u8], largura: usize, altura: usize, out: &mut Vec<u8>) {
    let bytes_por_linha = (largura + 1) / 2;
    out.clear();
    out.reserve(bytes_por_linha * altura);
    for y in 0..altura {
        let row = &luma[y * largura..(y + 1) * largura];
        let pairs = row.chunks_exact(2);
        let rem = pairs.remainder();
        for p in pairs {
            out.push((p[0] & 0xF0) | (p[1] >> 4));
        }
        if let Some(&last) = rem.first() {
            out.push(last & 0xF0);
        }
    }
}

/// Unsharp Mask inteiro 3x3 calibrado para compensar espalhamento óptico das microcápsulas E-Ink Carta.
/// Zero divisões no loop interno: `/ 9` -> `(* 7282) >> 16` e `* 4 / 10` -> `(* 26214) >> 16`.
pub fn unsharp_mask_eink(src: &[u8], dst: &mut [u8], largura: usize, altura: usize) {
    if largura < 3 || altura < 3 || src.len() < largura * altura || dst.len() < largura * altura {
        let n = src.len().min(dst.len());
        dst[..n].copy_from_slice(&src[..n]);
        return;
    }
    dst[..largura].copy_from_slice(&src[..largura]);
    let ultima = (altura - 1) * largura;
    dst[ultima..ultima + largura].copy_from_slice(&src[ultima..ultima + largura]);

    for y in 1..(altura - 1) {
        let prev = &src[(y - 1) * largura..y * largura];
        let curr = &src[y * largura..(y + 1) * largura];
        let next = &src[(y + 1) * largura..(y + 2) * largura];
        let out = &mut dst[y * largura..(y + 1) * largura];

        out[0] = curr[0];
        out[largura - 1] = curr[largura - 1];

        for x in 1..(largura - 1) {
            let centro = curr[x] as i32;
            let soma = prev[x - 1] as i32
                + prev[x] as i32
                + prev[x + 1] as i32
                + curr[x - 1] as i32
                + centro
                + curr[x + 1] as i32
                + next[x - 1] as i32
                + next[x] as i32
                + next[x + 1] as i32;
            // Multiplicacao fixa exata para 0..2295: floor(soma / 9) == (soma * 7282) >> 16
            let media = (soma * 7282) >> 16;
            let diff = centro - media;
            let filtrado = if diff >= 3 || diff <= -3 {
                // diff * 0.4 sem divisao: (diff * 26214) >> 16
                let ganho = (diff * 26214) >> 16;
                (centro + ganho).clamp(0, 255)
            } else {
                centro
            };
            out[x] = filtrado as u8;
        }
    }
}

/// Dithering Atkinson para 16 níveis (4-bit) — propaga 6/8 do erro mantendo alto contraste no E-Ink.
pub fn atkinson_dither_4bit(luma: &mut [u8], largura: usize, altura: usize) {
    if largura == 0 || altura == 0 || luma.len() < largura * altura {
        return;
    }
    let mut work: Vec<i16> = luma.iter().map(|&v| v as i16).collect();
    for y in 0..altura {
        for x in 0..largura {
            let idx = y * largura + x;
            let antigo = work[idx].clamp(0, 255);
            // (antigo * 15 + 127) / 255 sem divisao: ((antigo * 15 + 127) * 257) >> 16
            let nivel = (((antigo as i32 * 15 + 127) * 257) >> 16).clamp(0, 15) as i16;
            let novo = (nivel << 4) | nivel;
            work[idx] = novo;
            let erro = (antigo - novo) >> 3;
            if erro != 0 {
                if x + 1 < largura {
                    work[idx + 1] += erro;
                }
                if x + 2 < largura {
                    work[idx + 2] += erro;
                }
                if y + 1 < altura {
                    let prox = idx + largura;
                    if x > 0 {
                        work[prox - 1] += erro;
                    }
                    work[prox] += erro;
                    if x + 1 < largura {
                        work[prox + 1] += erro;
                    }
                }
                if y + 2 < altura {
                    work[idx + 2 * largura] += erro;
                }
            }
            luma[idx] = novo as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn testa_quantizacao_e_empacotamento_4bit() {
        let rgb = [255, 255, 255, 0, 0, 0, 128, 128, 128, 240, 240, 240];
        let mut luma = [0u8; 4];
        rgb_para_luma8(&rgb, &mut luma);
        limpar_e_quantizar_carta_8bpp(&mut luma);
        assert_eq!(luma[0], 0xFF);
        assert_eq!(luma[1], 0x00);
        assert_eq!(luma[3], 0xFF);

        let mut packed = Vec::new();
        empacotar_4bit_carta(&luma, 4, 1, &mut packed);
        assert_eq!(packed.len(), 2);
        assert_eq!(packed[0], 0xF0);
    }

    #[test]
    fn divisao_fixa_por_9_e_exata_em_todo_intervalo_3x3() {
        for soma in 0..=(255 * 9) {
            assert_eq!((soma * 7282) >> 16, soma / 9, "divergencia em soma={soma}");
        }
    }

    #[test]
    fn lut_carta_corresponde_exatamente_a_formula_original() {
        for v in 0..=255usize {
            let esperado = if v >= 230 {
                0xFF
            } else if v <= 28 {
                0x00
            } else {
                let n4 = (v * 15 + 127) / 255;
                ((n4 << 4) | n4) as u8
            };
            assert_eq!(LUT_CARTA_Y8[v], esperado, "divergencia em v={v}");
        }
    }
}
