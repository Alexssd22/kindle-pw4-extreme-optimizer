//! Biblioteca do motor ultraleve `kindle-reader-fb` sobre `/dev/fb0` (`imx_epdc_v2_fb`).

pub mod biblioteca_ext;
pub mod bloqueio_ui;
pub mod busca_ui;
pub mod capas_kcov;
pub mod config_ui;
pub mod documento;
pub mod epdc_fb;
pub mod hardware_pw4;
pub mod indexador_rapido;
pub mod input_evdev;
pub mod page_ahead;
pub mod shell_fb;
pub mod tipografia;
pub mod ui_moderna;
pub mod wifi_ui;

use documento::DocumentoPaginado;
use epdc_fb::{DispositivoEpdcFb, ModoWaveformEpdc, MxcfbRect};
use input_evdev::{AcaoLeitor, CoalescedorEntrada, EventoEvdevBruto, ALTURA_BARRA_MENU_PX};
use page_ahead::MotorPageAheadY8;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EstadoPosicaoLeitura {
    pub titulo_obra: String,
    pub pagina_atual: usize,
    pub escala_fonte: usize,
}

/// Controlador integrado do Leitor Nativo Framebuffer (`EPDC` + `Page-Ahead N+1` + `Input Coalescing`).
pub struct SessaoLeitorFb {
    pub fb: DispositivoEpdcFb,
    pub doc: DocumentoPaginado,
    pub motor_paginas: MotorPageAheadY8,
    pub coalescedor: CoalescedorEntrada,
    pub pagina_atual: usize,
    pub intervalo_full_refresh: usize,
    viradas_desde_full_refresh: usize,
    pub encerrado: bool,
}

impl SessaoLeitorFb {
    pub fn iniciar(
        mut fb: DispositivoEpdcFb,
        doc: DocumentoPaginado,
        pagina_inicial: usize,
        intervalo_full_refresh: usize,
    ) -> Result<Self, String> {
        let largura = fb.largura();
        let altura = fb.altura();
        let pag_ini = pagina_inicial.min(doc.total_paginas().saturating_sub(1));

        let mut motor_paginas = MotorPageAheadY8::novo(largura, altura);
        motor_paginas.invalidar_e_preparar(&doc, pag_ini);

        let quadro = motor_paginas.obter_quadro_pronto_para_envio(&doc, pag_ini);
        fb.apresentar_regiao_y8(
            quadro,
            MxcfbRect::tela_inteira(largura as u32, altura as u32),
            ModoWaveformEpdc::Gc16PaginaCompleta,
            false,
        )?;

        Ok(Self {
            fb,
            doc,
            motor_paginas,
            coalescedor: CoalescedorEntrada::novo(largura as i32, altura as i32),
            pagina_atual: pag_ini,
            intervalo_full_refresh: intervalo_full_refresh.max(1),
            viradas_desde_full_refresh: 0,
            encerrado: false,
        })
    }

    /// Processa uma rajada de eventos brutos (aplicando *Input Coalescing* anti-fila) e atualiza
    /// o painel EPDC no modo ótimo (`DU` para menu, `GC16` com *Page-Ahead* $N+1$ para páginas).
    pub fn processar_eventos(&mut self, eventos: &[EventoEvdevBruto]) -> Result<Option<AcaoLeitor>, String> {
        let Some(acao) = self.coalescedor.processar_rajada_evdev(eventos) else {
            return Ok(None);
        };
        self.executar_acao(acao)?;
        Ok(Some(acao))
    }

    pub fn executar_acao(&mut self, acao: AcaoLeitor) -> Result<(), String> {
        let largura = self.fb.largura() as u32;
        let altura = self.fb.altura() as u32;

        match acao {
            AcaoLeitor::ProximaPagina { passos } => {
                let nova = (self.pagina_atual + passos).min(self.doc.total_paginas().saturating_sub(1));
                if nova != self.pagina_atual {
                    self.transicionar_para_pagina(nova, false)?;
                }
            }
            AcaoLeitor::PaginaAnterior { passos } => {
                let nova = self.pagina_atual.saturating_sub(passos);
                if nova != self.pagina_atual {
                    self.transicionar_para_pagina(nova, false)?;
                }
            }
            AcaoLeitor::AlternarMenuRapido => {
                self.coalescedor.menu_visivel = !self.coalescedor.menu_visivel;
                let regiao_barra = MxcfbRect {
                    top: 0,
                    left: 0,
                    width: largura,
                    height: (ALTURA_BARRA_MENU_PX as u32).min(altura),
                };
                if self.coalescedor.menu_visivel {
                    let quadro_menu = self
                        .motor_paginas
                        .compor_menu_rapido_du(&self.doc, self.pagina_atual);
                    self.fb.apresentar_regiao_y8(
                        quadro_menu,
                        regiao_barra,
                        ModoWaveformEpdc::DuRapidoMenu,
                        false,
                    )?;
                } else {
                    // Restaura instantaneamente a faixa superior a partir da página atual residente!
                    let quadro_limpo = self
                        .motor_paginas
                        .obter_quadro_pronto_para_envio(&self.doc, self.pagina_atual);
                    self.fb.apresentar_regiao_y8(
                        quadro_limpo,
                        regiao_barra,
                        ModoWaveformEpdc::DuRapidoMenu,
                        false,
                    )?;
                }
            }
            AcaoLeitor::ProximoCapitulo => {
                self.coalescedor.menu_visivel = false;
                let destino = self.doc.pagina_proximo_capitulo(self.pagina_atual);
                self.transicionar_para_pagina(destino, true)?;
            }
            AcaoLeitor::CapituloAnterior => {
                self.coalescedor.menu_visivel = false;
                let destino = self.doc.pagina_capitulo_anterior(self.pagina_atual);
                self.transicionar_para_pagina(destino, true)?;
            }
            AcaoLeitor::AumentarFonte => {
                self.alterar_escala_fonte(self.doc.escala_fonte + 1)?;
            }
            AcaoLeitor::DiminuirFonte => {
                self.alterar_escala_fonte(self.doc.escala_fonte.saturating_sub(1))?;
            }
            AcaoLeitor::ForcarLimpezaCompleta => {
                self.coalescedor.menu_visivel = false;
                self.transicionar_para_pagina(self.pagina_atual, true)?;
            }
            AcaoLeitor::SairLeitor => {
                self.coalescedor.menu_visivel = false;
                self.encerrado = true;
            }
        }
        Ok(())
    }

    fn transicionar_para_pagina(&mut self, destino: usize, forcar_full: bool) -> Result<(), String> {
        self.pagina_atual = destino;
        self.viradas_desde_full_refresh += 1;
        let usar_full = forcar_full || self.viradas_desde_full_refresh >= self.intervalo_full_refresh;
        if usar_full {
            self.viradas_desde_full_refresh = 0;
        }

        let modo = if usar_full {
            ModoWaveformEpdc::Gc16PaginaCompleta
        } else {
            ModoWaveformEpdc::Gc16PaginaParcial
        };

        // 1. Obtém buffer Y8 (em < 1 µs se houve acerto especulativo Page-Ahead N+1!)
        let quadro = self
            .motor_paginas
            .obter_quadro_pronto_para_envio(&self.doc, destino);

        // 2. Envia para /dev/fb0 e dispara MXCFB_SEND_UPDATE sem bloquear a CPU
        let largura = self.fb.largura() as u32;
        let altura = self.fb.altura() as u32;
        self.fb.apresentar_regiao_y8(
            quadro,
            MxcfbRect::tela_inteira(largura, altura),
            modo,
            false,
        )?;

        // 3. Enquanto o hardware EPDC atualiza a tela física, pré-renderiza especulativamente N+1!
        self.motor_paginas
            .preencher_vizinhos_especulativos(&self.doc, destino);

        Ok(())
    }

    fn alterar_escala_fonte(&mut self, nova_escala: usize) -> Result<(), String> {
        let escala_clamped = nova_escala.clamp(2, 5);
        if escala_clamped == self.doc.escala_fonte {
            return Ok(());
        }
        let proporcao = (self.pagina_atual as f64) / (self.doc.total_paginas() as f64);
        self.doc
            .repaginar(self.fb.largura(), self.fb.altura(), escala_clamped);
        let nova_pag = ((proporcao * (self.doc.total_paginas() as f64)).floor() as usize)
            .min(self.doc.total_paginas().saturating_sub(1));
        self.pagina_atual = nova_pag;
        self.coalescedor.menu_visivel = false;
        self.motor_paginas.invalidar_e_preparar(&self.doc, nova_pag);
        self.transicionar_para_pagina(nova_pag, true)
    }

    /// Salva a posição atual de leitura de forma atômica (`.tmp` + `sync_all` + `rename`).
    pub fn salvar_estado_atomico(&self, caminho: &Path) -> io::Result<()> {
        let estado = EstadoPosicaoLeitura {
            titulo_obra: self.doc.titulo_obra.clone(),
            pagina_atual: self.pagina_atual,
            escala_fonte: self.doc.escala_fonte,
        };
        if let Some(pai) = caminho.parent() {
            if !pai.as_os_str().is_empty() {
                fs::create_dir_all(pai)?;
            }
        }
        let json = serde_json::to_vec_pretty(&estado)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let tmp = caminho.with_extension(format!("json.{}.tmp", std::process::id()));
        {
            let mut arq = File::create(&tmp)?;
            arq.write_all(&json)?;
            arq.sync_all()?;
        }
        fs::rename(&tmp, caminho)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documento::livro_demonstracao_pt_br;
    use crate::epdc_fb::{ALTURA_FB_PADRAO, LARGURA_FB_PADRAO};

    #[test]
    fn fluxo_completo_sessao_com_menu_du_e_page_ahead() {
        let fb = DispositivoEpdcFb::novo_simulado();
        let doc = DocumentoPaginado::carregar_de_texto(
            "Obra Teste".into(),
            livro_demonstracao_pt_br(),
            LARGURA_FB_PADRAO,
            ALTURA_FB_PADRAO,
            4,
        );
        let mut sessao = SessaoLeitorFb::iniciar(fb, doc, 0, 12).unwrap();
        assert_eq!(sessao.fb.estatisticas.refreshes_gc16_completo, 1);

        // Abre e fecha menu superior -> deve acionar 2 refreshes DU ultrarrápidos
        sessao.executar_acao(AcaoLeitor::AlternarMenuRapido).unwrap();
        sessao.executar_acao(AcaoLeitor::AlternarMenuRapido).unwrap();
        assert_eq!(sessao.fb.estatisticas.refreshes_du, 2);

        // Vira página N -> N+1 -> deve acertar o buffer especulativo Page-Ahead!
        sessao
            .executar_acao(AcaoLeitor::ProximaPagina { passos: 1 })
            .unwrap();
        assert_eq!(sessao.pagina_atual, 1);
        assert_eq!(
            sessao.motor_paginas.telemetria.acertos_especulativos_n_mais_1,
            1
        );
        assert_eq!(sessao.fb.estatisticas.refreshes_gc16_parcial, 1);
    }
}
