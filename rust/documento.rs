//! Paginador UTF-8 estruturado com detecção automática de capítulos e quebra de linha
//! por palavras inteiras adaptada à geometria `1072x1448` do Kindle Paperwhite 4.

use crate::tipografia::{ALTURA_GLIFO_BASE, LARGURA_GLIFO_BASE};

#[derive(Debug, Clone)]
pub struct LinhaRenderizavel {
    pub texto: String,
    pub eh_titulo_capitulo: bool,
}

#[derive(Debug, Clone)]
pub struct PaginaDocumento {
    pub indice_capitulo: usize,
    pub titulo_capitulo: String,
    pub linhas: Vec<LinhaRenderizavel>,
}

#[derive(Debug, Clone)]
pub struct CapituloIndice {
    pub titulo: String,
    pub pagina_inicial: usize,
}

pub struct DocumentoPaginado {
    pub titulo_obra: String,
    texto_original: String,
    pub escala_fonte: usize,
    pub paginas: Vec<PaginaDocumento>,
    pub capitulos: Vec<CapituloIndice>,
}

impl DocumentoPaginado {
    pub fn carregar_de_texto(
        titulo_obra: String,
        texto_utf8: String,
        largura_tela: usize,
        altura_tela: usize,
        escala_fonte: usize,
    ) -> Self {
        let mut doc = Self {
            titulo_obra,
            texto_original: texto_utf8,
            escala_fonte: escala_fonte.clamp(2, 5),
            paginas: Vec::new(),
            capitulos: Vec::new(),
        };
        doc.repaginar(largura_tela, altura_tela, doc.escala_fonte);
        doc
    }

    /// Re-pagina todo o livro para uma nova escala tipográfica preservando a estrutura de capítulos.
    pub fn repaginar(&mut self, largura_tela: usize, altura_tela: usize, nova_escala: usize) {
        self.escala_fonte = nova_escala.clamp(2, 5);
        self.paginas.clear();
        self.capitulos.clear();

        let margem_x = 56usize;
        let margem_topo = 64usize;
        let rodape_altura = 68usize;
        let largura_util = largura_tela.saturating_sub(margem_x * 2).max(120);
        let altura_util = altura_tela
            .saturating_sub(margem_topo + rodape_altura)
            .max(120);

        let avanco_char = (LARGURA_GLIFO_BASE + 1) * self.escala_fonte;
        let altura_linha = (ALTURA_GLIFO_BASE + 5) * self.escala_fonte;
        let max_cols = (largura_util / avanco_char).max(12);
        let max_linhas_pagina = (altura_util / altura_linha).max(4);

        let mut indice_cap_atual = 0usize;
        let mut titulo_cap_atual = "Início".to_string();
        let mut linhas_atuais: Vec<LinhaRenderizavel> = Vec::with_capacity(max_linhas_pagina);

        self.capitulos.push(CapituloIndice {
            titulo: titulo_cap_atual.clone(),
            pagina_inicial: 0,
        });

        for linha_bruta in self.texto_original.lines() {
            let limpa = linha_bruta.trim_end();
            let aparada = limpa.trim();

            if eh_cabecalho_capitulo(aparada) {
                if !linhas_atuais.is_empty() {
                    self.paginas.push(PaginaDocumento {
                        indice_capitulo: indice_cap_atual,
                        titulo_capitulo: titulo_cap_atual.clone(),
                        linhas: std::mem::take(&mut linhas_atuais),
                    });
                }
                titulo_cap_atual = aparada.trim_start_matches('#').trim().to_string();
                indice_cap_atual = self.capitulos.len();
                self.capitulos.push(CapituloIndice {
                    titulo: titulo_cap_atual.clone(),
                    pagina_inicial: self.paginas.len(),
                });

                for parte in quebrar_paragrafo_em_linhas(&titulo_cap_atual, max_cols) {
                    linhas_atuais.push(LinhaRenderizavel {
                        texto: parte,
                        eh_titulo_capitulo: true,
                    });
                }
                linhas_atuais.push(LinhaRenderizavel {
                    texto: String::new(),
                    eh_titulo_capitulo: false,
                });
                continue;
            }

            if aparada.is_empty() {
                if !linhas_atuais.is_empty() && linhas_atuais.len() < max_linhas_pagina {
                    linhas_atuais.push(LinhaRenderizavel {
                        texto: String::new(),
                        eh_titulo_capitulo: false,
                    });
                }
                if linhas_atuais.len() >= max_linhas_pagina {
                    self.paginas.push(PaginaDocumento {
                        indice_capitulo: indice_cap_atual,
                        titulo_capitulo: titulo_cap_atual.clone(),
                        linhas: std::mem::take(&mut linhas_atuais),
                    });
                }
                continue;
            }

            for linha_quebrada in quebrar_paragrafo_em_linhas(aparada, max_cols) {
                linhas_atuais.push(LinhaRenderizavel {
                    texto: linha_quebrada,
                    eh_titulo_capitulo: false,
                });
                if linhas_atuais.len() >= max_linhas_pagina {
                    self.paginas.push(PaginaDocumento {
                        indice_capitulo: indice_cap_atual,
                        titulo_capitulo: titulo_cap_atual.clone(),
                        linhas: std::mem::take(&mut linhas_atuais),
                    });
                }
            }
        }

        if !linhas_atuais.is_empty() || self.paginas.is_empty() {
            self.paginas.push(PaginaDocumento {
                indice_capitulo: indice_cap_atual,
                titulo_capitulo: titulo_cap_atual,
                linhas: linhas_atuais,
            });
        }
    }

    #[inline]
    pub fn total_paginas(&self) -> usize {
        self.paginas.len().max(1)
    }

    pub fn pagina_proximo_capitulo(&self, pagina_atual: usize) -> usize {
        for cap in &self.capitulos {
            if cap.pagina_inicial > pagina_atual {
                return cap.pagina_inicial;
            }
        }
        self.total_paginas().saturating_sub(1)
    }

    pub fn pagina_capitulo_anterior(&self, pagina_atual: usize) -> usize {
        let mut candidato = 0usize;
        for cap in &self.capitulos {
            if cap.pagina_inicial < pagina_atual {
                candidato = cap.pagina_inicial;
            } else {
                break;
            }
        }
        candidato
    }
}

fn eh_cabecalho_capitulo(linha: &str) -> bool {
    if linha.is_empty() || linha.chars().count() > 80 {
        return false;
    }
    if linha.starts_with("# ") || linha.starts_with("## ") {
        return true;
    }
    let maiusc = linha.to_uppercase();
    maiusc.starts_with("CAPÍTULO ")
        || maiusc.starts_with("CAPITULO ")
        || maiusc.starts_with("PARTE ")
        || maiusc.starts_with("PRÓLOGO")
        || maiusc.starts_with("EPÍLOGO")
}

fn quebrar_paragrafo_em_linhas(paragrafo: &str, max_cols: usize) -> Vec<String> {
    let mut saida = Vec::new();
    let mut linha_atual = String::new();
    let mut cols_atual = 0usize;

    for palavra in paragrafo.split_whitespace() {
        let tam_palavra = palavra.chars().count();
        if cols_atual == 0 {
            if tam_palavra <= max_cols {
                linha_atual.push_str(palavra);
                cols_atual = tam_palavra;
            } else {
                // Palavra maior que a largura máxima: divide em blocos exatos de caracteres UTF-8
                let mut acum = String::new();
                let mut c_count = 0;
                for ch in palavra.chars() {
                    acum.push(ch);
                    c_count += 1;
                    if c_count == max_cols {
                        saida.push(std::mem::take(&mut acum));
                        c_count = 0;
                    }
                }
                if !acum.is_empty() {
                    linha_atual = acum;
                    cols_atual = c_count;
                }
            }
        } else if cols_atual + 1 + tam_palavra <= max_cols {
            linha_atual.push(' ');
            linha_atual.push_str(palavra);
            cols_atual += 1 + tam_palavra;
        } else {
            saida.push(std::mem::take(&mut linha_atual));
            cols_atual = 0;
            if tam_palavra <= max_cols {
                linha_atual.push_str(palavra);
                cols_atual = tam_palavra;
            } else {
                // Palavra maior que max_cols após quebra de linha: divide sem nunca cortar texto
                let mut acum = String::new();
                let mut c_count = 0;
                for ch in palavra.chars() {
                    acum.push(ch);
                    c_count += 1;
                    if c_count == max_cols {
                        saida.push(std::mem::take(&mut acum));
                        c_count = 0;
                    }
                }
                if !acum.is_empty() {
                    linha_atual = acum;
                    cols_atual = c_count;
                }
            }
        }
    }

    if !linha_atual.is_empty() {
        saida.push(linha_atual);
    }
    saida
}

/// Texto de demonstração em `pt-BR` quando nenhum arquivo externo é fornecido.
pub fn livro_demonstracao_pt_br() -> String {
    "\
# Capítulo 1 — Arquitetura Nativa E-Ink Carta

Este leitor opera diretamente sobre o framebuffer /dev/fb0 do controlador NXP i.MX6SLL (EPDC v2) em luminância Y8 pura (1072 por 1448 pixels, 300 ppi), eliminando completamente a máquina virtual Java e camadas intermediárias pesadas.

Enquanto você lê a página atual com 0% de uso de CPU em estado WFI, a página seguinte já se encontra 100% pré-renderizada e quantizada nos 16 níveis nativos do painel E-Ink Carta em um buffer especulativo de 1,52 MB.

# Capítulo 2 — Coalescência de Entrada e Waveform DU

Toques rápidos acumulados durante a transição física das microcápsulas são coalescidos em tempo real no descritor não-bloqueante /dev/input/eventX: em vez de piscar a tela repetidas vezes, o motor salta diretamente para a página de destino em uma única atualização GC16.

Toque na faixa superior da tela para acionar o Menu Rápido instantâneo em modo Direct Update (DU monocromático de ~120 ms), permitindo navegar entre capítulos, ajustar a escala da fonte ou encerrar com segurança."
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagina_livro_utf8_com_capitulos_e_salto() {
        let doc = DocumentoPaginado::carregar_de_texto(
            "Demo".into(),
            livro_demonstracao_pt_br(),
            1072,
            1448,
            4,
        );
        assert!(doc.total_paginas() >= 2);
        assert!(doc.capitulos.len() >= 2);
        let prox_cap = doc.pagina_proximo_capitulo(0);
        assert!(prox_cap > 0);
        assert_eq!(doc.pagina_capitulo_anterior(prox_cap), 0);
    }
}
