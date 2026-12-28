//! Primitivas gráficas modernas Aero / Degradê / Cantos Arredondados em `Y8` para E-Ink Carta.
//!
//! 100% aritmética inteira (zero float, zero alocação heap):
//! - Cantos arredondados rápidos via `slice::fill` no miolo;
//! - Degradê vertical suave com *ordered dithering* Bayer 4x4 calibrado para 16 tons Carta;
//! - Cartões Aero com sombra projetada suave, brilho vitrificado superior e borda fina;
//! - Botões Pílula, Barras de Progresso Pílula e Interruptores *Toggle* `ON/OFF`.

use crate::tipografia::{desenhar_texto_utf8_y8, ALTURA_GLIFO_BASE, LARGURA_GLIFO_BASE};
use std::borrow::Cow;

/// Largura exata em pixels de uma string renderizada por `desenhar_texto_utf8_y8` na `escala` dada.
#[inline]
pub fn largura_texto_px(texto: &str, escala: usize) -> usize {
    let esc = escala.clamp(1, 6);
    let n = texto.chars().count();
    if n == 0 {
        0
    } else {
        let avanco = (LARGURA_GLIFO_BASE + 1) * esc;
        n * avanco - esc
    }
}

/// Altura exata em pixels de uma linha renderizada na `escala` dada.
#[inline]
pub fn altura_texto_px(escala: usize) -> usize {
    ALTURA_GLIFO_BASE * escala.clamp(1, 6)
}

/// Trunca uma string UTF-8 para caber em `max_px` na `escala` informada (com `..` se necessário).
/// Retorna `Cow::Borrowed` sem alocação no heap quando o texto já cabe.
pub fn ajustar_texto_para_largura<'a>(texto: &'a str, escala: usize, max_px: usize) -> Cow<'a, str> {
    if largura_texto_px(texto, escala) <= max_px {
        return Cow::Borrowed(texto);
    }
    let esc = escala.clamp(1, 6);
    let avanco = (LARGURA_GLIFO_BASE + 1) * esc;
    let max_chars = (max_px + esc) / avanco.max(1);
    if max_chars <= 2 {
        return Cow::Owned(texto.chars().take(max_chars).collect());
    }
    let mut s: String = texto.chars().take(max_chars - 2).collect();
    s.push_str("..");
    Cow::Owned(s)
}

/// Desenha texto alinhado à esquerda, garantindo que jamais ultrapasse `x + max_w`.
#[allow(clippy::too_many_arguments)]
pub fn desenhar_texto_limitado_y8(
    buf: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: usize,
    y: usize,
    max_w: usize,
    texto: &str,
    escala: usize,
    cor: u8,
) {
    let ajustado = ajustar_texto_para_largura(texto, escala, max_w);
    desenhar_texto_utf8_y8(buf, fb_w, fb_h, x, y, &ajustado, escala, cor);
}

/// Desenha texto centralizado com limite mínimo de escala (`escala_min`) para nunca ficar
/// ilegível em tela 300 ppi (trunca limpo com `..` na `escala_min` se o texto for longo).
#[allow(clippy::too_many_arguments)]
pub fn desenhar_texto_centralizado_min_escala_y8(
    buf: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    bx: usize,
    by: usize,
    bw: usize,
    bh: usize,
    texto: &str,
    escala_preferida: usize,
    escala_min: usize,
    cor: u8,
) {
    if texto.is_empty() || bw < 8 || bh < 8 {
        return;
    }
    let max_w = bw.saturating_sub(8);
    let max_h = bh.saturating_sub(4);
    let min_e = escala_min.clamp(1, 6);
    let mut esc = escala_preferida.clamp(min_e, 6);
    while esc > min_e && (largura_texto_px(texto, esc) > max_w || altura_texto_px(esc) > max_h) {
        esc -= 1;
    }
    let ajustado = ajustar_texto_para_largura(texto, esc, max_w);
    let tw = largura_texto_px(&ajustado, esc);
    let th = altura_texto_px(esc);
    let tx = bx + bw.saturating_sub(tw) / 2;
    let ty = by + bh.saturating_sub(th) / 2;
    desenhar_texto_utf8_y8(buf, fb_w, fb_h, tx, ty, &ajustado, esc, cor);
}

/// Desenha texto perfeitamente centralizado (horizontal e vertical) dentro da caixa `(bx, by, bw, bh)`.
/// Reduz automaticamente a escala (até `1`) e aplica truncamento seguro se necessário, impedindo
/// qualquer texto de vazar para fora do botão, tecla ou cartão.
#[allow(clippy::too_many_arguments)]
pub fn desenhar_texto_centralizado_y8(
    buf: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    bx: usize,
    by: usize,
    bw: usize,
    bh: usize,
    texto: &str,
    escala_preferida: usize,
    cor: u8,
) {
    desenhar_texto_centralizado_min_escala_y8(
        buf,
        fb_w,
        fb_h,
        bx,
        by,
        bw,
        bh,
        texto,
        escala_preferida,
        1,
        cor,
    );
}

/// Matriz Bayer 4x4 (0..15) para suavizar degradês nos 16 tons físicos do E-Ink Carta sem banding.
const BAYER4: [[i32; 4]; 4] = [
    [0, 8, 2, 10],
    [12, 4, 14, 6],
    [3, 11, 1, 9],
    [15, 7, 13, 5],
];

/// Pré-computa a tabela de recuos horizontais `[0..r)` na stack em O(r) (zero alocação heap).
#[inline]
fn calcular_tabela_cantos(r: usize, tabela: &mut [u8; 64]) -> usize {
    let r_eff = r.min(63);
    if r_eff == 0 {
        return 0;
    }
    let r2 = (r_eff as i32) * (r_eff as i32);
    let mut inset = r_eff;
    for dy in 0..r_eff {
        let y = (r_eff - 1 - dy) as i32;
        let y2 = y * y;
        while inset > 0 {
            let x_prev = (r_eff - inset) as i32;
            if x_prev * x_prev + y2 <= r2 {
                inset -= 1;
            } else {
                break;
            }
        }
        tabela[dy] = inset as u8;
    }
    r_eff
}

#[inline]
fn inset_tabela(ly: usize, rh: usize, r_eff: usize, tabela: &[u8; 64]) -> usize {
    if r_eff == 0 {
        return 0;
    }
    if ly < r_eff {
        tabela[ly] as usize
    } else if ly >= rh.saturating_sub(r_eff) {
        tabela[rh - 1 - ly] as usize
    } else {
        0
    }
}

/// Preenche um retângulo com cantos arredondados usando `slice::fill` (velocidade de `memset`).
#[allow(clippy::too_many_arguments)]
pub fn desenhar_retangulo_arredondado_y8(
    buf: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: usize,
    y: usize,
    rw: usize,
    rh: usize,
    raio: usize,
    cor: u8,
) {
    if rw == 0 || rh == 0 || x >= fb_w || y >= fb_h {
        return;
    }
    let mut tab = [0u8; 64];
    let r_eff = calcular_tabela_cantos(raio.min(rw / 2).min(rh / 2), &mut tab);
    let max_y = rh.min(fb_h - y);
    for ly in 0..max_y {
        let ins = inset_tabela(ly, rh, r_eff, &tab);
        let x0 = (x + ins).min(fb_w);
        let x1 = (x + rw.saturating_sub(ins)).min(fb_w);
        if x1 > x0 {
            let off = (y + ly) * fb_w;
            buf[off + x0..off + x1].fill(cor);
        }
    }
}

/// Desenha retângulo arredondado com degradê vertical suave (ponto fixo Q16 + Bayer 4x4 em blocos de 4B).
/// Zero divisões inteiras no loop de linhas e zero `clamp` por pixel no ARMv7 Cortex-A9.
#[allow(clippy::too_many_arguments)]
pub fn desenhar_degrade_arredondado_y8(
    buf: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: usize,
    y: usize,
    rw: usize,
    rh: usize,
    raio: usize,
    cor_topo: u8,
    cor_base: u8,
) {
    if rw == 0 || rh == 0 || x >= fb_w || y >= fb_h {
        return;
    }
    if cor_topo == cor_base {
        desenhar_retangulo_arredondado_y8(buf, fb_w, fb_h, x, y, rw, rh, raio, cor_topo);
        return;
    }
    let mut tab = [0u8; 64];
    let r_eff = calcular_tabela_cantos(raio.min(rw / 2).min(rh / 2), &mut tab);
    let max_y = rh.min(fb_h - y);
    let denom = (rh.saturating_sub(1)).max(1) as i32;
    let dc = (cor_base as i32) - (cor_topo as i32);
    // 1 única divisão para todo o retângulo (ponto fixo Q16)
    let passo_q16 = (dc << 16) / denom;
    let mut val_q16 = (cor_topo as i32) << 16;

    for ly in 0..max_y {
        let ins = inset_tabela(ly, rh, r_eff, &tab);
        let x0 = (x + ins).min(fb_w);
        let x1 = (x + rw.saturating_sub(ins)).min(fb_w);
        if x1 > x0 {
            let val = val_q16 >> 16;
            let bayer_row = &BAYER4[(y + ly) & 3];
            // Pré-computa padrão de 4 bytes rotacionado para o alinhamento inicial (x0 & 3)
            let fase = x0 & 3;
            let pat = [
                (val + bayer_row[fase & 3] - 8).clamp(0, 255) as u8,
                (val + bayer_row[(fase + 1) & 3] - 8).clamp(0, 255) as u8,
                (val + bayer_row[(fase + 2) & 3] - 8).clamp(0, 255) as u8,
                (val + bayer_row[(fase + 3) & 3] - 8).clamp(0, 255) as u8,
            ];
            let off = (y + ly) * fb_w;
            let fatia = &mut buf[off + x0..off + x1];
            let mut chunks = fatia.chunks_exact_mut(4);
            for c in &mut chunks {
                c.copy_from_slice(&pat);
            }
            for (k, px) in chunks.into_remainder().iter_mut().enumerate() {
                *px = pat[k];
            }
        }
        val_q16 += passo_q16;
    }
}

/// Desenha contorno fino arredondado (`espessura` px) ao redor de um retângulo.
#[allow(clippy::too_many_arguments)]
pub fn desenhar_borda_arredondada_y8(
    buf: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: usize,
    y: usize,
    rw: usize,
    rh: usize,
    raio: usize,
    espessura: usize,
    cor: u8,
) {
    if rw == 0 || rh == 0 || espessura == 0 || x >= fb_w || y >= fb_h {
        return;
    }
    let mut tab = [0u8; 64];
    let r_eff = calcular_tabela_cantos(raio.min(rw / 2).min(rh / 2), &mut tab);
    let max_y = rh.min(fb_h - y);
    for ly in 0..max_y {
        let ins = inset_tabela(ly, rh, r_eff, &tab);
        let x0 = (x + ins).min(fb_w);
        let x1 = (x + rw.saturating_sub(ins)).min(fb_w);
        if x1 <= x0 {
            continue;
        }
        let off = (y + ly) * fb_w;
        if ly < espessura || ly >= rh.saturating_sub(espessura) {
            buf[off + x0..off + x1].fill(cor);
        } else {
            let l_end = (x0 + espessura).min(x1);
            let r_start = x1.saturating_sub(espessura).max(x0);
            buf[off + x0..off + l_end].fill(cor);
            buf[off + r_start..off + x1].fill(cor);
        }
    }
}

/// Cartão Aero moderno: sombra suave projetada + degradê arredondado + filete de brilho vitrificado + borda.
#[allow(clippy::too_many_arguments)]
pub fn desenhar_cartao_aero_y8(
    buf: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: usize,
    y: usize,
    rw: usize,
    rh: usize,
    raio: usize,
    cor_topo: u8,
    cor_base: u8,
    cor_borda: u8,
) {
    // 1. Sombra suave projetada (+4, +5 px)
    desenhar_retangulo_arredondado_y8(buf, fb_w, fb_h, x + 4, y + 5, rw, rh, raio, 0xCC);
    // 2. Corpo em degradê suave
    desenhar_degrade_arredondado_y8(buf, fb_w, fb_h, x, y, rw, rh, raio, cor_topo, cor_base);
    // 3. Reflexo Aero vitrificado (linha luminosa interna no topo)
    if rw > raio * 2 + 8 && y + 3 < fb_h {
        let gx0 = (x + raio + 2).min(fb_w);
        let gx1 = (x + rw.saturating_sub(raio + 2)).min(fb_w);
        if gx1 > gx0 {
            let off = (y + 3) * fb_w;
            let cor_brilho = cor_topo.saturating_add(24);
            buf[off + gx0..off + gx1].fill(cor_brilho);
        }
    }
    // 4. Borda fina arredondada
    desenhar_borda_arredondada_y8(buf, fb_w, fb_h, x, y, rw, rh, raio, 2, cor_borda);
}

/// Botão Pílula moderno (estilo capsular com degradê opcional quando em destaque).
#[allow(clippy::too_many_arguments)]
pub fn desenhar_pilula_y8(
    buf: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: usize,
    y: usize,
    rw: usize,
    rh: usize,
    destaque: bool,
    linha1: &str,
    linha2: &str,
) {
    let raio = (rh / 2).min(24);
    if destaque {
        desenhar_cartao_aero_y8(buf, fb_w, fb_h, x, y, rw, rh, raio, 0x38, 0x10, 0x00);
    } else {
        desenhar_cartao_aero_y8(buf, fb_w, fb_h, x, y, rw, rh, raio, 0xFE, 0xE6, 0x33);
    }
    let cor_txt = if destaque { 0xFF } else { 0x00 };
    let cor_sub = if destaque { 0xDD } else { 0x33 };
    if linha2.is_empty() {
        let esc_pref = if rh >= 84 { 3 } else { 2 };
        desenhar_texto_centralizado_min_escala_y8(
            buf, fb_w, fb_h, x, y, rw, rh, linha1, esc_pref, 2, cor_txt,
        );
    } else {
        // Alta legibilidade 300 ppi: tenta escala 3 (36 px) na linha 1 e NUNCA baixa de escala 2 (24 px) na linha 2!
        let max_w = rw.saturating_sub(10);
        let esc1 = if rh >= 96 && largura_texto_px(linha1, 3) <= max_w { 3 } else { 2 };
        let esc2 = 2usize;
        let h1 = altura_texto_px(esc1);
        let h2 = altura_texto_px(esc2);
        let gap = if rh >= 104 { 12usize } else { 8usize };
        let bloco_h = h1 + gap + h2;
        let y_ini = y + rh.saturating_sub(bloco_h) / 2;
        desenhar_texto_centralizado_min_escala_y8(
            buf, fb_w, fb_h, x, y_ini, rw, h1, linha1, esc1, 2, cor_txt,
        );
        desenhar_texto_centralizado_min_escala_y8(
            buf,
            fb_w,
            fb_h,
            x,
            y_ini + h1 + gap,
            rw,
            h2,
            linha2,
            esc2,
            2,
            cor_sub,
        );
    }
}

/// Interruptor deslizante moderno (`ON` / `OFF`) em estilo cápsula arredondada.
pub fn desenhar_toggle_aero_y8(
    buf: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: usize,
    y: usize,
    ativo: bool,
) {
    let tw = 112usize;
    let th = 46usize;
    let r = th / 2;
    let pino = 36usize;
    let pad = 5usize;
    if ativo {
        desenhar_degrade_arredondado_y8(buf, fb_w, fb_h, x, y, tw, th, r, 0x38, 0x14);
        desenhar_borda_arredondada_y8(buf, fb_w, fb_h, x, y, tw, th, r, 2, 0x00);
        // Bolinha branca à direita
        desenhar_retangulo_arredondado_y8(buf, fb_w, fb_h, x + tw - pino - pad, y + pad, pino, pino, pino / 2, 0xFF);
        // Texto "ON" centralizado na área livre esquerda
        desenhar_texto_centralizado_y8(buf, fb_w, fb_h, x + 6, y, tw - pino - pad - 8, th, "ON", 2, 0xFF);
    } else {
        desenhar_degrade_arredondado_y8(buf, fb_w, fb_h, x, y, tw, th, r, 0xE8, 0xCC);
        desenhar_borda_arredondada_y8(buf, fb_w, fb_h, x, y, tw, th, r, 2, 0x44);
        // Bolinha branca à esquerda
        desenhar_retangulo_arredondado_y8(buf, fb_w, fb_h, x + pad, y + pad, pino, pino, pino / 2, 0xFF);
        desenhar_borda_arredondada_y8(buf, fb_w, fb_h, x + pad, y + pad, pino, pino, pino / 2, 1, 0x44);
        // Texto "OFF" centralizado na área livre direita
        let area_x = x + pad + pino + 2;
        let area_w = tw.saturating_sub(pad + pino + 8);
        desenhar_texto_centralizado_y8(buf, fb_w, fb_h, area_x, y, area_w, th, "OFF", 2, 0x33);
    }
}

/// Barra de progresso arredondada estilo pílula.
#[allow(clippy::too_many_arguments)]
pub fn desenhar_barra_progresso_pilula_y8(
    buf: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: usize,
    y: usize,
    rw: usize,
    rh: usize,
    pct: u8,
) {
    let r = (rh / 2).max(2);
    desenhar_retangulo_arredondado_y8(buf, fb_w, fb_h, x, y, rw, rh, r, 0xD8);
    let fill = (rw * (pct.min(100) as usize)) / 100;
    if fill >= 4 {
        desenhar_degrade_arredondado_y8(buf, fb_w, fb_h, x, y, fill, rh, r, 0x44, 0x10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cartao_aero_e_toggle_desenham_sem_panic_e_com_cantos_arredondados() {
        let mut buf = vec![0xFFu8; 400 * 300];
        desenhar_cartao_aero_y8(&mut buf, 400, 300, 20, 20, 200, 120, 18, 0xF8, 0xDC, 0x22);
        desenhar_toggle_aero_y8(&mut buf, 400, 300, 250, 40, true);
        desenhar_pilula_y8(&mut buf, 400, 300, 20, 180, 160, 56, true, "OK", "");
        // Canto extremo (20,20) permanece branco por causa do arredondamento
        assert_eq!(buf[20 * 400 + 20], 0xFF);
        // Centro do cartao foi preenchido com degradê
        assert!(buf[80 * 400 + 120] < 0xFF);
    }

    #[test]
    fn texto_centralizado_e_pilula_nunca_vazam_para_fora_da_caixa() {
        assert_eq!(largura_texto_px("OFF", 2), 52);
        assert_eq!(altura_texto_px(2), 24);

        let mut buf = vec![0xFFu8; 300 * 140];
        // Pílula estreita (120 px) com texto longo de 2 linhas
        desenhar_pilula_y8(&mut buf, 300, 140, 40, 20, 120, 88, false, "Ordem", "Nao lidos");
        // Coluna x = 168 (além da pílula + sombra 4px = 164) deve continuar 100% branca
        for y in 0..140 {
            assert_eq!(buf[y * 300 + 168], 0xFF, "vazamento detectado na linha {y}");
            assert_eq!(buf[y * 300 + 35], 0xFF, "vazamento à esquerda na linha {y}");
        }
    }
}
