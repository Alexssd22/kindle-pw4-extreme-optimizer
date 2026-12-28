//! Tela de Pesquisa de Livros Nativa em `/dev/fb0` (Kindle Rust OS).
//!
//! Pesquisa incremental por letra com mínimo obrigatório de **3 caracteres**,
//! normalização de acentos `pt-BR` (insensível a maiúsculas/acentos) e abertura
//! direta do livro encontrado com 1 toque.

use crate::indexador_rapido::EntradaLivroCatalogo;
use crate::ui_moderna::{
    desenhar_cartao_aero_y8, desenhar_degrade_arredondado_y8, desenhar_pilula_y8,
    desenhar_texto_centralizado_y8, desenhar_texto_limitado_y8,
};

pub const MIN_LETRAS_PESQUISA: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultadoAcaoBusca {
    Continuar,
    RedesenharDu,
    RedesenharGc16,
    AbrirLivro(String),
    AplicarFiltroBiblioteca(String),
    Fechar,
}

#[derive(Debug, Clone, Default)]
pub struct EstadoBuscaUi {
    pub texto: String,
    pub resultados_indices: Vec<usize>,
    pub pag_resultados: usize,
}

impl EstadoBuscaUi {
    pub fn limpar(&mut self) {
        self.texto.clear();
        self.resultados_indices.clear();
        self.pag_resultados = 0;
    }

    /// Atualiza os índices encontrados quando `texto` possui ao menos 3 caracteres.
    pub fn atualizar_resultados(&mut self, livros: &[EntradaLivroCatalogo]) {
        self.resultados_indices.clear();
        self.pag_resultados = 0;
        let q = normalizar_pt_br(self.texto.trim());
        if q.chars().count() < MIN_LETRAS_PESQUISA {
            return;
        }
        for (idx, livro) in livros.iter().enumerate() {
            if normalizar_pt_br(&livro.arquivo).contains(&q) {
                self.resultados_indices.push(idx);
            }
        }
    }

    pub fn desenhar(&self, buf: &mut [u8], w: usize, h: usize, livros: &[EntradaLivroCatalogo]) {
        desenhar_degrade_arredondado_y8(buf, w, h, 0, 0, w, h, 0, 0xF8, 0xE6);

        // 1. Cabeçalho Aero escuro
        desenhar_cartao_aero_y8(buf, w, h, 18, 10, w - 36, 96, 22, 0x36, 0x10, 0x00);
        desenhar_texto_limitado_y8(buf, w, h, 40, 22, w - 80, "PESQUISAR LIVROS", 3, 0xFF);
        let sub = if self.texto.chars().count() < MIN_LETRAS_PESQUISA {
            format!("Digite pelo menos {MIN_LETRAS_PESQUISA} letras para exibir os resultados")
        } else {
            format!("{} livro(s) encontrado(s) - toque no livro para abrir", self.resultados_indices.len())
        };
        desenhar_texto_limitado_y8(buf, w, h, 40, 66, w - 80, &sub, 2, 0xE0);

        // 2. Campo de texto em cápsula Aero (y = 118..194)
        desenhar_cartao_aero_y8(buf, w, h, 24, 118, w - 48, 76, 22, 0xFF, 0xF0, 0x22);
        let exib = if self.texto.is_empty() {
            "(digite 3 ou mais letras abaixo)".to_string()
        } else {
            format!("{}_", self.texto)
        };
        desenhar_texto_centralizado_y8(buf, w, h, 36, 118, w - 72, 76, &exib, 3, 0x00);

        // 3. Área de resultados clicáveis (y = 208..620 -> até 4 cartões grandes de 96 px)
        let y_res0 = 208usize;
        let alt_res = 100usize;
        let por_pag = 4usize;
        if self.texto.chars().count() < MIN_LETRAS_PESQUISA {
            desenhar_cartao_aero_y8(buf, w, h, 36, 300, w - 72, 160, 22, 0xFF, 0xEE, 0x55);
            let faltam = MIN_LETRAS_PESQUISA.saturating_sub(self.texto.chars().count());
            let msg = format!("Faltam {faltam} letra(s) para iniciar a pesquisa");
            desenhar_texto_centralizado_y8(buf, w, h, 50, 300, w - 100, 160, &msg, 3, 0x33);
        } else if self.resultados_indices.is_empty() {
            desenhar_cartao_aero_y8(buf, w, h, 36, 300, w - 72, 160, 22, 0xFF, 0xEE, 0x55);
            desenhar_texto_centralizado_y8(
                buf,
                w,
                h,
                50,
                300,
                w - 100,
                160,
                "Nenhum livro encontrado com esse termo",
                3,
                0x33,
            );
        } else {
            let ini = self.pag_resultados * por_pag;
            let fim = (ini + por_pag).min(self.resultados_indices.len());
            for (slot, &idx) in self.resultados_indices[ini..fim].iter().enumerate() {
                if let Some(livro) = livros.get(idx) {
                    let y = y_res0 + slot * alt_res;
                    desenhar_cartao_aero_y8(buf, w, h, 24, y + 4, w - 48, alt_res - 10, 18, 0xFF, 0xEE, 0x33);
                    desenhar_texto_limitado_y8(buf, w, h, 44, y + 16, w - 88, &livro.arquivo, 3, 0x00);
                    let mb = livro.tamanho_bytes as f64 / (1024.0 * 1024.0);
                    let info = format!("{} | {:.1}MB | Toque para abrir", livro.formato.to_uppercase(), mb);
                    desenhar_texto_limitado_y8(buf, w, h, 44, y + 58, w - 88, &info, 2, 0x55);
                }
            }
        }

        // 4. Teclado QWERTY compacto (4 linhas em y = 636..1276, 160 px por linha)
        let linhas = teclado_busca_linhas();
        let y_ini = 636usize;
        let alt_lin = 160usize;
        for (r, teclas) in linhas.iter().enumerate() {
            let y = y_ini + r * alt_lin;
            let cols = teclas.len();
            let kw = w / cols;
            for (c, rot) in teclas.iter().enumerate() {
                let x = c * kw;
                desenhar_cartao_aero_y8(
                    buf,
                    w,
                    h,
                    x + 4,
                    y + 6,
                    kw - 8,
                    alt_lin - 12,
                    16,
                    0xFF,
                    0xE6,
                    0x33,
                );
                desenhar_texto_centralizado_y8(
                    buf,
                    w,
                    h,
                    x + 4,
                    y + 6,
                    kw - 8,
                    alt_lin - 12,
                    rot,
                    3,
                    0x00,
                );
            }
        }

        // 5. Rodapé com 4 botões Pílula grandes (y = h - 148)
        let y_rod = h.saturating_sub(148);
        let bw = (w - 32) / 4;
        desenhar_pilula_y8(buf, w, h, 16 + 6, y_rod + 22, bw - 12, 102, false, "Limpar", "");
        desenhar_pilula_y8(buf, w, h, 16 + bw + 6, y_rod + 22, bw - 12, 102, false, "Mais >", "");
        desenhar_pilula_y8(buf, w, h, 16 + bw * 2 + 6, y_rod + 22, bw - 12, 102, false, "Filtrar", "");
        desenhar_pilula_y8(buf, w, h, 16 + bw * 3 + 6, y_rod + 22, bw - 12, 102, true, "Fechar", "");
    }

    pub fn processar_toque(
        &mut self,
        x: i32,
        y: i32,
        w: usize,
        h: usize,
        livros: &[EntradaLivroCatalogo],
    ) -> ResultadoAcaoBusca {
        let y_rod = (h.saturating_sub(148)) as i32;
        if y >= y_rod {
            let col = ((x.clamp(0, w as i32 - 1) * 4) / (w as i32).max(1)).clamp(0, 3);
            return match col {
                0 => {
                    self.limpar();
                    ResultadoAcaoBusca::RedesenharDu
                }
                1 => {
                    let total_pags = self.resultados_indices.len().div_ceil(4).max(1);
                    if total_pags > 1 {
                        self.pag_resultados = (self.pag_resultados + 1) % total_pags;
                        ResultadoAcaoBusca::RedesenharDu
                    } else {
                        ResultadoAcaoBusca::Continuar
                    }
                }
                2 => {
                    if self.texto.chars().count() >= MIN_LETRAS_PESQUISA {
                        ResultadoAcaoBusca::AplicarFiltroBiblioteca(self.texto.clone())
                    } else {
                        ResultadoAcaoBusca::Continuar
                    }
                }
                _ => ResultadoAcaoBusca::Fechar,
            };
        }

        // Toque em um resultado (y = 208..608)
        if y >= 208 && y < 608 && self.texto.chars().count() >= MIN_LETRAS_PESQUISA {
            let slot = ((y - 208) / 100) as usize;
            let pos = self.pag_resultados * 4 + slot;
            if let Some(&idx) = self.resultados_indices.get(pos) {
                if let Some(livro) = livros.get(idx) {
                    return ResultadoAcaoBusca::AbrirLivro(livro.arquivo.clone());
                }
            }
            return ResultadoAcaoBusca::Continuar;
        }

        // Teclado QWERTY (4 linhas em y = 636..1276)
        if y >= 636 && y < 636 + 4 * 160 {
            let r = ((y - 636) / 160) as usize;
            let linhas = teclado_busca_linhas();
            if let Some(teclas) = linhas.get(r) {
                let cols = teclas.len() as i32;
                let c = ((x.clamp(0, w as i32 - 1) * cols) / (w as i32).max(1)).clamp(0, cols - 1)
                    as usize;
                match teclas[c] {
                    "<-" => {
                        self.texto.pop();
                    }
                    "ESP" => {
                        if !self.texto.is_empty() && self.texto.chars().count() < 32 {
                            self.texto.push(' ');
                        }
                    }
                    ch => {
                        if self.texto.chars().count() < 32 {
                            self.texto.push_str(ch);
                        }
                    }
                }
                self.atualizar_resultados(livros);
                return ResultadoAcaoBusca::RedesenharDu;
            }
        }

        ResultadoAcaoBusca::Continuar
    }
}

fn teclado_busca_linhas() -> [&'static [&'static str]; 4] {
    [
        &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
        &["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
        &["a", "s", "d", "f", "g", "h", "j", "k", "l", "<-"],
        &["z", "x", "c", "v", "b", "n", "m", "-", ".", "ESP"],
    ]
}

/// Normaliza texto para minúsculas sem acentos `pt-BR` para pesquisa tolerante.
pub fn normalizar_pt_br(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let low = match ch {
            'á' | 'à' | 'â' | 'ã' | 'Á' | 'À' | 'Â' | 'Ã' => 'a',
            'é' | 'ê' | 'É' | 'Ê' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'ô' | 'õ' | 'Ó' | 'Ô' | 'Õ' => 'o',
            'ú' | 'ü' | 'Ú' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            outro => outro.to_ascii_lowercase(),
        };
        out.push(low);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pesquisa_exige_minimo_3_letras_e_ignora_acentos() {
        let livros = vec![
            EntradaLivroCatalogo {
                arquivo: "Matemática Básica.pdf".into(),
                formato: "pdf".into(),
                tamanho_bytes: 1000,
                paginas_estimadas: None,
                modificado_ts: 0,
            },
            EntradaLivroCatalogo {
                arquivo: "Python Fluente.pdf".into(),
                formato: "pdf".into(),
                tamanho_bytes: 2000,
                paginas_estimadas: None,
                modificado_ts: 0,
            },
        ];
        let mut busca = EstadoBuscaUi::default();
        busca.texto = "ma".into();
        busca.atualizar_resultados(&livros);
        assert!(busca.resultados_indices.is_empty(), "< 3 letras nao deve retornar");

        busca.texto = "mat".into();
        busca.atualizar_resultados(&livros);
        assert_eq!(busca.resultados_indices, vec![0]);

        busca.texto = "bas".into();
        busca.atualizar_resultados(&livros);
        assert_eq!(busca.resultados_indices, vec![0]);
    }
}
