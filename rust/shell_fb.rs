//! Interface / Launcher Nativo Ultra-Rápido em Rust direto sobre `/dev/fb0` (EPDC `Y8`).
//!
//! Substitui a pilha pesada da Amazon (`cvm` Java + `KPPMainApp` React Native + `pillow` WebKit)
//! por um shell estático minimalista (~10 MB RAM, 0% CPU ocioso) com:
//! - Listagem instantânea da Biblioteca via `indexador_rapido` (< 90 ms);
//! - Controle direto de brilho (`/sys/class/backlight/bl/brightness`);
//! - Leitura direta de bateria (`/sys/class/power_supply/bd71827_bat/capacity`);
//! - Abertura imediata de livros no motor C/C++ do KOReader (`/mnt/us/koreader/reader.lua`);
//! - Botão seguro "Amazon" para restaurar a interface padrão quando desejado.

use crate::epdc_fb::{DispositivoEpdcFb, ModoWaveformEpdc, MxcfbRect};
use crate::indexador_rapido::{indexar_biblioteca_rapida, CatalogoRapido};
use crate::input_evdev::{
    EventoEvdevBruto, ABS_MT_POSITION_X, ABS_MT_POSITION_Y, ABS_MT_TRACKING_ID, ABS_X, ABS_Y,
    BTN_TOUCH, EV_ABS, EV_KEY, KEY_ESC, KEY_Q,
};
use crate::tipografia::{desenhar_texto_utf8_y8, preencher_retangulo_y8};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const ITENS_POR_PAGINA: usize = 10;
const ALTURA_CABECALHO: usize = 124;
const ALTURA_RODAPE: usize = 136;
const CAMINHO_BACKLIGHT: &str = "/sys/class/backlight/bl/brightness";
const CAMINHO_BACKLIGHT_MAX: &str = "/sys/class/backlight/bl/max_brightness";
const CAMINHO_BATERIA_CAP: &str = "/sys/class/power_supply/bd71827_bat/capacity";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcaoShell {
    AbrirLivro(PathBuf),
    PaginaAnterior,
    ProximaPagina,
    DiminuirBrilho,
    AumentarBrilho,
    VoltarAmazon,
    Nenhuma,
}

pub struct EstadoShellFb {
    pub diretorio_livros: PathBuf,
    pub catalogo: CatalogoRapido,
    pub pagina_atual: usize,
    pub largura: usize,
    pub altura: usize,
    pub buffer_y8: Vec<u8>,
    pub encerrado: bool,
    pub ultimo_render_ms: f64,
    // Rastreamento simples de toque (x, y)
    x_toque: i32,
    y_toque: i32,
    toque_ativo: bool,
    ultimo_toque_ms: u64,
}

impl EstadoShellFb {
    pub fn iniciar(diretorio: &Path, largura: usize, altura: usize) -> Result<Self, String> {
        let catalogo = indexar_biblioteca_rapida(diretorio)?;
        Ok(Self {
            diretorio_livros: diretorio.to_path_buf(),
            catalogo,
            pagina_atual: 0,
            largura,
            altura,
            buffer_y8: vec![0xFFu8; largura * altura],
            encerrado: false,
            ultimo_render_ms: 0.0,
            x_toque: 0,
            y_toque: 0,
            toque_ativo: false,
            ultimo_toque_ms: 0,
        })
    }

    pub fn total_paginas(&self) -> usize {
        self.catalogo.livros.len().div_ceil(ITENS_POR_PAGINA).max(1)
    }

    /// Renderiza a interface completa da Biblioteca no backbuffer `Y8` (1-bit/alto contraste ideal para DU/GC16).
    pub fn desenhar_quadro(&mut self) {
        let t0 = Instant::now();
        self.buffer_y8.fill(0xFF);
        let w = self.largura;
        let h = self.altura;

        // 1. Cabeçalho em faixa preta invertida (alto contraste E-Ink)
        preencher_retangulo_y8(&mut self.buffer_y8, w, h, 0, 0, w, ALTURA_CABECALHO, 0x00);
        desenhar_texto_utf8_y8(
            &mut self.buffer_y8,
            w,
            h,
            28,
            24,
            "KINDLE RUST OS - MODO ULTRA-RAPIDO",
            3,
            0xFF,
        );

        let bat_pct = ler_bateria_pct();
        let (brilho_cur, brilho_max) = ler_brilho_atual();
        let brilho_pct = if brilho_max > 0 {
            (brilho_cur * 100) / brilho_max
        } else {
            0
        };
        let status = format!(
            "Bateria: {}% | Brilho: {}% | {} livros | Pag. {}/{}",
            bat_pct,
            brilho_pct,
            self.catalogo.total_livros,
            self.pagina_atual + 1,
            self.total_paginas()
        );
        desenhar_texto_utf8_y8(&mut self.buffer_y8, w, h, 28, 76, &status, 2, 0xFF);

        // 2. Lista de livros (10 cartões limpos por página)
        let area_lista_y = ALTURA_CABECALHO + 12;
        let area_lista_h = h.saturating_sub(ALTURA_CABECALHO + ALTURA_RODAPE + 24);
        let alt_item = (area_lista_h / ITENS_POR_PAGINA).max(60);

        let inicio = self.pagina_atual * ITENS_POR_PAGINA;
        let fim = (inicio + ITENS_POR_PAGINA).min(self.catalogo.livros.len());

        if self.catalogo.livros.is_empty() {
            desenhar_texto_utf8_y8(
                &mut self.buffer_y8,
                w,
                h,
                40,
                area_lista_y + 40,
                "Nenhum livro encontrado na pasta.",
                3,
                0x00,
            );
        } else {
            for (slot, idx) in (inicio..fim).enumerate() {
                let livro = &self.catalogo.livros[idx];
                let y = area_lista_y + slot * alt_item;

                // Linha divisória sutil
                if slot > 0 {
                    preencher_retangulo_y8(&mut self.buffer_y8, w, h, 24, y, w - 48, 2, 0x88);
                }

                // Título truncado de forma segura em caracteres UTF-8
                let titulo_limpo = truncar_utf8(&livro.arquivo, 44);
                let linha_titulo = format!("{:02}. {}", idx + 1, titulo_limpo);
                desenhar_texto_utf8_y8(&mut self.buffer_y8, w, h, 32, y + 16, &linha_titulo, 3, 0x00);

                let mb = livro.tamanho_bytes as f64 / (1024.0 * 1024.0);
                let meta = format!("{}  |  {:.1} MB", livro.formato.to_uppercase(), mb);
                desenhar_texto_utf8_y8(&mut self.buffer_y8, w, h, 32, y + 62, &meta, 2, 0x44);
            }
        }

        // 3. Rodapé com 5 botões grandes
        let y_rodape = h.saturating_sub(ALTURA_RODAPE);
        preencher_retangulo_y8(&mut self.buffer_y8, w, h, 0, y_rodape, w, 4, 0x00);
        let botoes = ["< Ant.", "Prox. >", "Brilho -", "Brilho +", "Amazon"];
        let larg_btn = w / botoes.len();
        for (i, rotulo) in botoes.iter().enumerate() {
            let x = i * larg_btn;
            if i > 0 {
                preencher_retangulo_y8(
                    &mut self.buffer_y8,
                    w,
                    h,
                    x,
                    y_rodape + 14,
                    2,
                    ALTURA_RODAPE.saturating_sub(28),
                    0x00,
                );
            }
            desenhar_texto_utf8_y8(
                &mut self.buffer_y8,
                w,
                h,
                x + 28,
                y_rodape + 52,
                rotulo,
                3,
                0x00,
            );
        }

        self.ultimo_render_ms = t0.elapsed().as_secs_f64() * 1000.0;
    }

    /// Mapeia coordenada `(x, y)` tocada na tela para uma `AcaoShell`.
    pub fn decodificar_toque(&self, x: i32, y: i32) -> AcaoShell {
        let w = self.largura as i32;
        let h = self.altura as i32;
        let y_rodape = h - ALTURA_RODAPE as i32;

        if y >= y_rodape {
            let col = ((x.clamp(0, w - 1) * 5) / w.max(1)).clamp(0, 4);
            return match col {
                0 => AcaoShell::PaginaAnterior,
                1 => AcaoShell::ProximaPagina,
                2 => AcaoShell::DiminuirBrilho,
                3 => AcaoShell::AumentarBrilho,
                _ => AcaoShell::VoltarAmazon,
            };
        }

        let area_lista_y = (ALTURA_CABECALHO + 12) as i32;
        if y >= area_lista_y && y < y_rodape {
            let area_lista_h = (h - ALTURA_CABECALHO as i32 - ALTURA_RODAPE as i32 - 24).max(1);
            let alt_item = (area_lista_h / ITENS_POR_PAGINA as i32).max(60);
            let slot = ((y - area_lista_y) / alt_item) as usize;
            let idx = self.pagina_atual * ITENS_POR_PAGINA + slot;
            if let Some(livro) = self.catalogo.livros.get(idx) {
                return AcaoShell::AbrirLivro(self.diretorio_livros.join(&livro.arquivo));
            }
        }

        AcaoShell::Nenhuma
    }

    pub fn processar_rajada_evdev(&mut self, eventos: &[EventoEvdevBruto]) -> AcaoShell {
        let mut acao_final = AcaoShell::Nenhuma;
        for ev in eventos {
            match ev.tipo {
                EV_ABS => match ev.codigo {
                    ABS_X | ABS_MT_POSITION_X => {
                        self.x_toque = ev.valor.clamp(0, self.largura as i32 - 1);
                    }
                    ABS_Y | ABS_MT_POSITION_Y => {
                        self.y_toque = ev.valor.clamp(0, self.altura as i32 - 1);
                    }
                    ABS_MT_TRACKING_ID => {
                        if ev.valor >= 0 {
                            self.toque_ativo = true;
                        } else if self.toque_ativo {
                            self.toque_ativo = false;
                            if ev.timestamp_ms.saturating_sub(self.ultimo_toque_ms) >= 120 {
                                self.ultimo_toque_ms = ev.timestamp_ms;
                                acao_final = self.decodificar_toque(self.x_toque, self.y_toque);
                            }
                        }
                    }
                    _ => {}
                },
                EV_KEY => {
                    if ev.codigo == BTN_TOUCH {
                        if ev.valor == 1 {
                            self.toque_ativo = true;
                        } else if ev.valor == 0 && self.toque_ativo {
                            self.toque_ativo = false;
                            if ev.timestamp_ms.saturating_sub(self.ultimo_toque_ms) >= 120 {
                                self.ultimo_toque_ms = ev.timestamp_ms;
                                acao_final = self.decodificar_toque(self.x_toque, self.y_toque);
                            }
                        }
                    } else if ev.valor == 1 && (ev.codigo == KEY_ESC || ev.codigo == KEY_Q) {
                        acao_final = AcaoShell::VoltarAmazon;
                    }
                }
                _ => {}
            }
        }
        acao_final
    }

    pub fn executar_acao(
        &mut self,
        fb: &mut DispositivoEpdcFb,
        acao: AcaoShell,
        modo_simulacao: bool,
    ) -> Result<(), String> {
        match acao {
            AcaoShell::Nenhuma => Ok(()),
            AcaoShell::PaginaAnterior => {
                if self.pagina_atual > 0 {
                    self.pagina_atual -= 1;
                    self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)?;
                }
                Ok(())
            }
            AcaoShell::ProximaPagina => {
                if self.pagina_atual + 1 < self.total_paginas() {
                    self.pagina_atual += 1;
                    self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)?;
                }
                Ok(())
            }
            AcaoShell::DiminuirBrilho => {
                if !modo_simulacao {
                    ajustar_brilho(-128);
                }
                self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
            }
            AcaoShell::AumentarBrilho => {
                if !modo_simulacao {
                    ajustar_brilho(128);
                }
                self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
            }
            AcaoShell::VoltarAmazon => {
                self.encerrado = true;
                Ok(())
            }
            AcaoShell::AbrirLivro(caminho) => {
                if !modo_simulacao {
                    abrir_livro_koreader(&caminho);
                }
                // Ao fechar o KOReader, redesenha a Biblioteca limpa em GC16
                self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
            }
        }
    }

    pub fn apresentar(
        &mut self,
        fb: &mut DispositivoEpdcFb,
        modo: ModoWaveformEpdc,
    ) -> Result<(), String> {
        self.desenhar_quadro();
        let rect = MxcfbRect::tela_inteira(self.largura as u32, self.altura as u32);
        fb.apresentar_regiao_y8(&self.buffer_y8, rect, modo, false)?;
        Ok(())
    }
}

fn truncar_utf8(s: &str, max_chars: usize) -> String {
    let total = s.chars().count();
    if total <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(3)).collect();
    out.push_str("...");
    out
}

fn ler_bateria_pct() -> u32 {
    fs::read_to_string(CAMINHO_BATERIA_CAP)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(100)
}

fn ler_brilho_atual() -> (i32, i32) {
    let cur = fs::read_to_string(CAMINHO_BACKLIGHT)
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(0);
    let max = fs::read_to_string(CAMINHO_BACKLIGHT_MAX)
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(2047);
    (cur, max.max(1))
}

fn ajustar_brilho(delta: i32) {
    let (cur, max) = ler_brilho_atual();
    let novo = (cur + delta).clamp(0, max);
    if let Ok(mut f) = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(CAMINHO_BACKLIGHT)
    {
        let _ = write!(f, "{novo}\n");
    }
}

fn abrir_livro_koreader(caminho: &Path) {
    // Executa o motor C/C++ do KOReader diretamente no framebuffer sem religar a pilha da Amazon
    let ko_dir = Path::new("/mnt/us/koreader");
    if ko_dir.join("reader.lua").exists() {
        let _ = Command::new("./reader.lua")
            .arg(caminho)
            .current_dir(ko_dir)
            .env("KOREADER_DIR", "/mnt/us/koreader")
            .env("LC_ALL", "en_US.UTF-8")
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_renderiza_e_decodifica_botoes_corretamente() {
        let tmp = std::env::temp_dir().join("teste_shell_fb_rust");
        let _ = fs::create_dir_all(&tmp);
        fs::write(tmp.join("livro_teste.pdf"), b"%PDF-1.4\n%%EOF").unwrap();

        let mut fb = DispositivoEpdcFb::novo_simulado();
        let mut shell = EstadoShellFb::iniciar(&tmp, fb.largura(), fb.altura()).unwrap();
        shell.apresentar(&mut fb, ModoWaveformEpdc::Gc16PaginaCompleta).unwrap();
        assert_eq!(shell.catalogo.total_livros, 1);
        assert!(matches!(
            shell.decodificar_toque(100, 1400),
            AcaoShell::PaginaAnterior
        ));
        assert!(matches!(
            shell.decodificar_toque(980, 1400),
            AcaoShell::VoltarAmazon
        ));
        assert!(matches!(
            shell.decodificar_toque(200, 180),
            AcaoShell::AbrirLivro(_)
        ));

        let _ = fs::remove_dir_all(&tmp);
    }
}
