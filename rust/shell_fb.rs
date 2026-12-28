//! Interface / Launcher Nativo Ultra-Rápido em Rust direto sobre `/dev/fb0` (EPDC `Y8`).
//!
//! Grade Visual 3x3 com Capas Ilustradas em cache binário `Y4` (`.kcov` — 39,3 KiB por capa)
//! mantidas em RAM (zero I/O de eMMC ao folhear páginas da Biblioteca, < 8 ms por tela),
//! controle direto de brilho (`/sys/class/backlight/bl`), bateria (`BD71827`), Modo Avião
//! (`lipc wirelessEnable`), Tempo de Inércia da tela (5/10/15/30/60 min, padrão 10 min via
//! `powerd`), calibração automática `goodix-ts` via `ioctl(EVIOCGABS)`, abertura direta no
//! motor C/C++ do KOReader e botão "Amazon" para retorno instantâneo.

use crate::biblioteca_ext::{
    filtrar_e_ordenar_livros, ler_progresso_koreader, ler_ultima_pagina_koreader,
    sincronizar_ultima_pagina_no_sdr, EstadoBibliotecaPersistente, ModoVisualizacao,
    PerfilDesempenho,
};
use crate::bloqueio_ui::{EstadoBloqueioUi, ModoBloqueio, ResultadoBloqueio};
use crate::busca_ui::{EstadoBuscaUi, ResultadoAcaoBusca};
use crate::config_ui::{
    sincronizar_timeout_koreader, EstadoConfigUi, ResultadoConfig,
};
use crate::epdc_fb::{DispositivoEpdcFb, ModoWaveformEpdc, MxcfbRect};
use crate::indexador_rapido::{indexar_biblioteca_rapida, CatalogoRapido};
use crate::input_evdev::{
    EventoEvdevBruto, ABS_MT_POSITION_X, ABS_MT_POSITION_Y, ABS_MT_TRACKING_ID, ABS_X, ABS_Y,
    BTN_TOUCH, EV_ABS, EV_KEY, KEY_ESC, KEY_Q,
};

const EV_SW: u16 = 0x05;
const SW_LID: u16 = 0x00;
const KEY_POWER: u16 = 116;
use crate::ui_moderna::{
    desenhar_barra_progresso_pilula_y8, desenhar_borda_arredondada_y8, desenhar_cartao_aero_y8,
    desenhar_degrade_arredondado_y8, desenhar_pilula_y8, desenhar_retangulo_arredondado_y8,
    desenhar_texto_centralizado_min_escala_y8, desenhar_texto_centralizado_y8,
    desenhar_texto_limitado_y8,
};
use crate::capas_kcov::*;
pub use crate::hardware_pw4::*;
use crate::wifi_ui::{EstadoWifiUi, ResultadoAcaoWifi};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

const COLS_GRADE: usize = 3;
const LINHAS_GRADE: usize = 3;
const ITENS_POR_PAGINA: usize = COLS_GRADE * LINHAS_GRADE; // 9 capas por página
const ALTURA_CABECALHO: usize = 128;
const ALTURA_RODAPE: usize = 152;
const CAPA_W_PADRAO: usize = 250;
const CAPA_H_PADRAO: usize = 276;

// Constantes de hardware/energia centralizadas em crate::hardware_pw4.

#[derive(Debug, Clone, Copy)]
pub struct CalibracaoTouch {
    pub x_min: i32,
    pub x_max: i32,
    pub y_min: i32,
    pub y_max: i32,
}

impl CalibracaoTouch {
    pub fn padrao(largura: usize, altura: usize) -> Self {
        Self {
            x_min: 0,
            x_max: (largura as i32 - 1).max(1),
            y_min: 0,
            y_max: (altura as i32 - 1).max(1),
        }
    }

    #[cfg(target_os = "linux")]
    pub fn detectar_hardware(largura: usize, altura: usize) -> Self {
        #[repr(C)]
        #[derive(Default)]
        struct InputAbsinfo {
            value: i32,
            minimum: i32,
            maximum: i32,
            fuzz: i32,
            flat: i32,
            resolution: i32,
        }
        const fn eviocgabs(axis: u32) -> libc::c_ulong {
            ((2u32 << 30) | (24u32 << 16) | ((b'E' as u32) << 8) | (0x40 + axis)) as libc::c_ulong
        }

        let mut cal = Self::padrao(largura, altura);
        for dev in ["/dev/input/event2", "/dev/input/event1"] {
            if let Ok(f) = fs::File::open(dev) {
                use std::os::unix::io::AsRawFd;
                let fd = f.as_raw_fd();
                let mut ax = InputAbsinfo::default();
                let mut ay = InputAbsinfo::default();
                let r1 = unsafe { libc::ioctl(fd, eviocgabs(ABS_MT_POSITION_X as u32) as _, &mut ax) };
                let r2 = unsafe { libc::ioctl(fd, eviocgabs(ABS_MT_POSITION_Y as u32) as _, &mut ay) };
                if r1 == 0 && r2 == 0 && ax.maximum > ax.minimum && ay.maximum > ay.minimum {
                    cal.x_min = ax.minimum;
                    cal.x_max = ax.maximum;
                    cal.y_min = ay.minimum;
                    cal.y_max = ay.maximum;
                    return cal;
                }
                let r3 = unsafe { libc::ioctl(fd, eviocgabs(ABS_X as u32) as _, &mut ax) };
                let r4 = unsafe { libc::ioctl(fd, eviocgabs(ABS_Y as u32) as _, &mut ay) };
                if r3 == 0 && r4 == 0 && ax.maximum > ax.minimum && ay.maximum > ay.minimum {
                    cal.x_min = ax.minimum;
                    cal.x_max = ax.maximum;
                    cal.y_min = ay.minimum;
                    cal.y_max = ay.maximum;
                    return cal;
                }
            }
        }
        cal
    }

    #[cfg(not(target_os = "linux"))]
    pub fn detectar_hardware(largura: usize, altura: usize) -> Self {
        Self::padrao(largura, altura)
    }

    #[inline]
    pub fn mapear_x(&self, raw_x: i32, largura: usize) -> i32 {
        let span = (self.x_max - self.x_min).max(1) as i64;
        let norm = ((raw_x - self.x_min) as i64 * (largura as i64 - 1)) / span;
        (norm as i32).clamp(0, largura as i32 - 1)
    }

    #[inline]
    pub fn mapear_y(&self, raw_y: i32, altura: usize) -> i32 {
        let span = (self.y_max - self.y_min).max(1) as i64;
        let norm = ((raw_y - self.y_min) as i64 * (altura as i64 - 1)) / span;
        (norm as i32).clamp(0, altura as i32 - 1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcaoShell {
    AbrirLivro(PathBuf),
    MenuLivroLongo(String),
    ToqueMenuLivro(i32, i32),
    PaginaAnterior,
    ProximaPagina,
    AlternarPainelBrilho,
    ToquePainelBrilho(i32),
    CiclarOrdenacaoRapida,
    AlternarVisualizacaoRapida,
    AbrirPesquisa,
    LimparPesquisa,
    ToqueBusca(i32, i32),
    AbrirGerenciadorWifi,
    AbrirConfiguracoes,
    ToqueWifi(i32, i32),
    ToqueConfig(i32, i32),
    ToqueBloqueio(i32, i32),
    EntrarRepouso,
    MenuEnergiaPower,
    VoltarAmazon,
    Nenhuma,
}

pub struct EstadoShellFb {
    pub diretorio_livros: PathBuf,
    pub diretorio_capas: PathBuf,
    pub catalogo: CatalogoRapido,
    pub estado_bib: EstadoBibliotecaPersistente,
    pub indices_visiveis: Vec<usize>,
    pub progresso_cache: HashMap<String, u8>,
    pub pagina_atual: usize,
    pub largura: usize,
    pub altura: usize,
    pub buffer_y8: Vec<u8>,
    pub cache_capas_ram: HashMap<u64, Vec<u8>>,
    pub timeout_tela_min: u32,
    pub bloqueio_ui: EstadoBloqueioUi,
    pub modo_wifi_aberto: bool,
    pub wifi_ui: EstadoWifiUi,
    pub modo_config_aberto: bool,
    pub config_ui: EstadoConfigUi,
    pub modo_busca_aberto: bool,
    pub busca_ui: EstadoBuscaUi,
    pub filtro_busca: String,
    pub painel_brilho_aberto: bool,
    pub menu_livro_longo: Option<String>,
    pub modo_seletor_boot: bool,
    pub escolha_boot_amazon: bool,
    pub encerrado: bool,
    pub ultimo_render_ms: f64,
    pub capas_carregadas_ultima_tela: usize,
    pub calibracao: CalibracaoTouch,
    x_toque: i32,
    y_toque: i32,
    toque_ativo: bool,
    inicio_toque_ms: u64,
    ultimo_toque_ms: u64,
    power_press_ms: Option<u64>,
    pub acordou_de_repouso: bool,
    pub voltou_do_koreader: bool,
    pub ignorar_power_ate: Option<Instant>,
    pub ultimo_power_ms: u64,
}

impl EstadoShellFb {
    pub fn iniciar(diretorio: &Path, largura: usize, altura: usize) -> Result<Self, String> {
        let catalogo = indexar_biblioteca_rapida(diretorio)?;
        let calibracao = CalibracaoTouch::detectar_hardware(largura, altura);
        let dir_capas = PathBuf::from(DIR_CAPAS_PADRAO);

        // Pré-carrega todas as capas `.kcov` (~866 KiB) na RAM uma única vez -> zero I/O ao folhear!
        let mut cache_capas_ram = HashMap::with_capacity(catalogo.livros.len());
        for livro in &catalogo.livros {
            let h = fnv1a64(&livro.arquivo);
            let p = dir_capas.join(format!("{h:016x}.kcov"));
            if let Ok(bytes) = fs::read(&p) {
                if bytes.len() >= 8 && &bytes[0..4] == b"KCOV" {
                    cache_capas_ram.insert(h, bytes);
                }
            }
        }

        let estado_bib = EstadoBibliotecaPersistente::carregar();
        let indices_visiveis = filtrar_e_ordenar_livros(&catalogo.livros, &estado_bib, "");
        let mut progresso_cache = HashMap::new();
        for l in &catalogo.livros {
            if let Some(pct) = ler_progresso_koreader(diretorio, &l.arquivo) {
                progresso_cache.insert(l.arquivo.clone(), pct);
            }
        }

        // Carrega tempo de inércia salvo ou aplica 10 minutos por padrão
        let timeout_tela_min = carregar_timeout_tela_min();
        #[cfg(target_os = "linux")]
        aplicar_timeout_tela_powerd(timeout_tela_min);

        Ok(Self {
            diretorio_livros: diretorio.to_path_buf(),
            diretorio_capas: dir_capas,
            catalogo,
            estado_bib,
            indices_visiveis,
            progresso_cache,
            pagina_atual: 0,
            largura,
            altura,
            buffer_y8: vec![0xFFu8; largura * altura],
            cache_capas_ram,
            timeout_tela_min,
            bloqueio_ui: EstadoBloqueioUi::detectar(),
            modo_wifi_aberto: false,
            wifi_ui: EstadoWifiUi::novo(),
            modo_config_aberto: false,
            config_ui: EstadoConfigUi::carregar(),
            modo_busca_aberto: false,
            busca_ui: EstadoBuscaUi::default(),
            filtro_busca: String::new(),
            painel_brilho_aberto: false,
            menu_livro_longo: None,
            modo_seletor_boot: false,
            escolha_boot_amazon: false,
            encerrado: false,
            ultimo_render_ms: 0.0,
            capas_carregadas_ultima_tela: 0,
            calibracao,
            x_toque: 0,
            y_toque: 0,
            toque_ativo: false,
            inicio_toque_ms: 0,
            ultimo_toque_ms: 0,
            power_press_ms: None,
            acordou_de_repouso: false,
            voltou_do_koreader: false,
            ignorar_power_ate: None,
            ultimo_power_ms: 0,
        })
    }

    /// Zera todo estado transitório de toque após acordar do `PM_SUSPEND_MEM`
    /// para evitar bloqueio de entrada na Tela de Bloqueio pós-suspensão.
    pub fn resetar_estado_entrada_pos_resume(&mut self) {
        self.toque_ativo = false;
        self.inicio_toque_ms = 0;
        self.ultimo_toque_ms = 0;
        self.power_press_ms = None;
        self.x_toque = 0;
        self.y_toque = 0;
    }

    pub fn itens_por_pagina(&self) -> usize {
        match self.estado_bib.visualizacao {
            ModoVisualizacao::Grade3x3 => ITENS_POR_PAGINA,
            ModoVisualizacao::ListaCompacta => 8,
        }
    }

    pub fn total_paginas(&self) -> usize {
        self.indices_visiveis.len().div_ceil(self.itens_por_pagina()).max(1)
    }

    pub fn atualizar_lista_visivel(&mut self) {
        self.indices_visiveis =
            filtrar_e_ordenar_livros(&self.catalogo.livros, &self.estado_bib, &self.filtro_busca);
        if self.pagina_atual >= self.total_paginas() {
            self.pagina_atual = 0;
        }
    }

    /// Renderiza Seletor de Boot, Tela de Bloqueio, Wi-Fi, Configurações ou Grade Visual 3x3.
    pub fn desenhar_quadro(&mut self) {
        let t0 = Instant::now();
        let w = self.largura;
        let h = self.altura;
        if self.modo_seletor_boot {
            desenhar_tela_seletor_boot(&mut self.buffer_y8, w, h);
            self.ultimo_render_ms = t0.elapsed().as_secs_f64() * 1000.0;
            return;
        }
        if self.bloqueio_ui.ativo {
            self.bloqueio_ui.desenhar(&mut self.buffer_y8, w, h);
            if self.config_ui.modo_escuro {
                inverter_buffer_y8(&mut self.buffer_y8);
            }
            self.ultimo_render_ms = t0.elapsed().as_secs_f64() * 1000.0;
            return;
        }
        if self.modo_wifi_aberto {
            self.wifi_ui.desenhar(&mut self.buffer_y8, w, h);
            if self.config_ui.modo_escuro {
                inverter_buffer_y8(&mut self.buffer_y8);
            }
            self.ultimo_render_ms = t0.elapsed().as_secs_f64() * 1000.0;
            return;
        }
        if self.modo_busca_aberto {
            self.busca_ui.desenhar(&mut self.buffer_y8, w, h, &self.catalogo.livros);
            if self.config_ui.modo_escuro {
                inverter_buffer_y8(&mut self.buffer_y8);
            }
            self.ultimo_render_ms = t0.elapsed().as_secs_f64() * 1000.0;
            return;
        }
        if self.modo_config_aberto {
            self.config_ui.desenhar(
                &mut self.buffer_y8,
                w,
                h,
                self.timeout_tela_min,
                self.estado_bib.perfil_desempenho.rotulo(),
                self.estado_bib.ordenacao.rotulo_completo(),
                self.estado_bib.visualizacao == ModoVisualizacao::Grade3x3,
            );
            if self.config_ui.modo_escuro {
                inverter_buffer_y8(&mut self.buffer_y8);
            }
            self.ultimo_render_ms = t0.elapsed().as_secs_f64() * 1000.0;
            return;
        }
        self.buffer_y8.fill(0xF2);
        self.capas_carregadas_ultima_tela = 0;

        // 1. Cabeçalho Aero em degradê escuro arredondado + botões rápidos [Lista/Grade] e [Buscar]
        desenhar_cartao_aero_y8(
            &mut self.buffer_y8,
            w,
            h,
            16,
            10,
            w - 32,
            ALTURA_CABECALHO - 14,
            22,
            0x36,
            0x10,
            0x00,
        );
        desenhar_texto_limitado_y8(
            &mut self.buffer_y8,
            w,
            h,
            36,
            24,
            640,
            "KINDLE RUST OS",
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
        let aviao_txt = if ler_wifi_ativo() { "ON" } else { "AVIAO" };
        let hora_txt = ler_hora_atual_hhmm();
        let status = if self.filtro_busca.is_empty() {
            format!(
                "{} | Bat:{}% | Luz:{}% | Pag.{}/{}",
                hora_txt,
                bat_pct,
                brilho_pct,
                self.pagina_atual + 1,
                self.total_paginas()
            )
        } else {
            format!(
                "Busca: \"{}\" ({}) | Pag.{}/{}",
                self.filtro_busca,
                self.indices_visiveis.len(),
                self.pagina_atual + 1,
                self.total_paginas()
            )
        };
        desenhar_texto_limitado_y8(&mut self.buffer_y8, w, h, 36, 74, 650, &status, 2, 0xE8);

        // Botões rápidos no topo direito: alternar Grade 3x3 <-> Lista (sem ícones) e Buscar
        let rot_visao = if self.estado_bib.visualizacao == ModoVisualizacao::Grade3x3 {
            "Lista"
        } else {
            "Grade"
        };
        let rot_busca = if self.filtro_busca.is_empty() {
            "Buscar"
        } else {
            "Limpar"
        };
        desenhar_pilula_y8(&mut self.buffer_y8, w, h, w - 364, 24, 166, 84, false, rot_visao, "");
        desenhar_pilula_y8(&mut self.buffer_y8, w, h, w - 188, 24, 166, 84, false, rot_busca, "");

        // 2. Biblioteca: Grade Visual 3x3 com capas OU Lista Limpa sem Ícones
        let area_y0 = ALTURA_CABECALHO + 10;
        let area_h = h.saturating_sub(ALTURA_CABECALHO + ALTURA_RODAPE + 18);
        let por_pag = self.itens_por_pagina();
        let inicio = self.pagina_atual * por_pag;
        let fim = (inicio + por_pag).min(self.indices_visiveis.len());

        if self.estado_bib.visualizacao == ModoVisualizacao::ListaCompacta {
            let alt_item = (area_h / por_pag).max(96);
            for (slot, pos) in (inicio..fim).enumerate() {
                let livro = &self.catalogo.livros[self.indices_visiveis[pos]];
                let y = area_y0 + slot * alt_item;
                // Cartão Aero horizontal limpo (ZERO ícones/capas) com título grande em escala 3!
                desenhar_cartao_aero_y8(
                    &mut self.buffer_y8,
                    w,
                    h,
                    20,
                    y + 6,
                    w - 40,
                    alt_item - 12,
                    18,
                    0xFF,
                    0xEE,
                    0x44,
                );
                desenhar_texto_limitado_y8(
                    &mut self.buffer_y8,
                    w,
                    h,
                    42,
                    y + 22,
                    w - 84,
                    &livro.arquivo,
                    3,
                    0x00,
                );
                let pct = self.progresso_cache.get(&livro.arquivo).copied().unwrap_or(0);
                let lido = self.estado_bib.livros.get(&livro.arquivo).map(|m| m.lido).unwrap_or(false);
                let pag_salva = self
                    .estado_bib
                    .livros
                    .get(&livro.arquivo)
                    .and_then(|m| m.ultima_pagina);
                let mb = livro.tamanho_bytes as f64 / (1024.0 * 1024.0);
                let sub = if lido {
                    format!("{} | {:.1}MB | LIDO", livro.formato.to_uppercase(), mb)
                } else if let Some(p) = pag_salva {
                    format!("{} | {:.1}MB | Pag.{} ({}%)", livro.formato.to_uppercase(), mb, p, pct)
                } else {
                    format!("{} | {:.1}MB | {}%", livro.formato.to_uppercase(), mb, pct)
                };
                desenhar_texto_limitado_y8(&mut self.buffer_y8, w, h, 42, y + 72, w - 84, &sub, 2, 0x44);
            }
        } else {
            let cel_w = w / COLS_GRADE;
            let cel_h = area_h / LINHAS_GRADE;
            for (slot, pos) in (inicio..fim).enumerate() {
                let livro = &self.catalogo.livros[self.indices_visiveis[pos]];
                let col = slot % COLS_GRADE;
                let lin = slot / COLS_GRADE;
                let cx = col * cel_w;
                let cy = area_y0 + lin * cel_h;

                let capa_w = CAPA_W_PADRAO.min(cel_w.saturating_sub(56));
                let capa_h = CAPA_H_PADRAO.min(cel_h.saturating_sub(122));
                let bx = cx + (cel_w.saturating_sub(capa_w)) / 2;
                let by = cy + 12;

                // Cartão Aero elevado com sombra suave envolvendo cada livro
                let card_x = cx + 10;
                let card_w = cel_w - 20;
                desenhar_cartao_aero_y8(
                    &mut self.buffer_y8,
                    w,
                    h,
                    card_x,
                    cy + 4,
                    card_w,
                    cel_h - 12,
                    18,
                    0xFF,
                    0xEC,
                    0x55,
                );

                let chave = fnv1a64(&livro.arquivo);
                let carregou = if let Some(bytes) = self.cache_capas_ram.get(&chave) {
                    desenhar_capa_kcov_bytes(bytes, &mut self.buffer_y8, w, h, bx, by, capa_w, capa_h)
                } else {
                    false
                };

                if carregou {
                    self.capas_carregadas_ultima_tela += 1;
                } else {
                    desenhar_capa_fallback(
                        &mut self.buffer_y8,
                        w,
                        h,
                        bx,
                        by,
                        capa_w,
                        capa_h,
                        &livro.arquivo,
                        &livro.formato,
                    );
                }

                // Moldura fina arredondada ao redor da capa
                desenhar_borda_arredondada_y8(&mut self.buffer_y8, w, h, bx, by, capa_w, capa_h, 8, 2, 0x22);

                // Barra de progresso pílula moderna abaixo da capa
                let pct = self.progresso_cache.get(&livro.arquivo).copied().unwrap_or(0);
                let lido = self.estado_bib.livros.get(&livro.arquivo).map(|m| m.lido).unwrap_or(false);
                desenhar_barra_progresso_pilula_y8(
                    &mut self.buffer_y8,
                    w,
                    h,
                    bx,
                    by + capa_h + 6,
                    capa_w,
                    8,
                    if lido { 100 } else { pct },
                );

                // Título em 2 linhas legíveis em escala 2 (24 px — NUNCA encolhe para escala 1!)
                let chars: Vec<char> = livro.arquivo.chars().collect();
                let l1: String = chars.iter().take(17).collect();
                let l2: String = if chars.len() > 17 {
                    let resto: String = chars.iter().skip(17).take(17).collect();
                    if chars.len() > 34 {
                        format!("{}..", resto.chars().take(15).collect::<String>())
                    } else {
                        resto
                    }
                } else {
                    String::new()
                };
                desenhar_texto_centralizado_min_escala_y8(
                    &mut self.buffer_y8,
                    w,
                    h,
                    card_x + 6,
                    by + capa_h + 18,
                    card_w - 12,
                    26,
                    &l1,
                    2,
                    2,
                    0x00,
                );
                if !l2.is_empty() {
                    desenhar_texto_centralizado_min_escala_y8(
                        &mut self.buffer_y8,
                        w,
                        h,
                        card_x + 6,
                        by + capa_h + 46,
                        card_w - 12,
                        26,
                        &l2,
                        2,
                        2,
                        0x11,
                    );
                }
                let mb = livro.tamanho_bytes as f64 / (1024.0 * 1024.0);
                let pag_salva = self
                    .estado_bib
                    .livros
                    .get(&livro.arquivo)
                    .and_then(|m| m.ultima_pagina);
                let sub = if lido {
                    format!("LIDO | {:.1}MB", mb)
                } else if let Some(p) = pag_salva {
                    format!("Pag.{} | {}%", p, pct)
                } else if pct > 0 {
                    format!("{}% | {:.1}MB", pct, mb)
                } else {
                    format!("{} | {:.1}MB", livro.formato.to_uppercase(), mb)
                };
                desenhar_texto_centralizado_min_escala_y8(
                    &mut self.buffer_y8,
                    w,
                    h,
                    card_x + 6,
                    by + capa_h + 74,
                    card_w - 12,
                    24,
                    &sub,
                    2,
                    2,
                    0x55,
                );
            }
        }

        // Overlay opcional: Predefinições rápidas de Brilho em pílulas Aero
        if self.painel_brilho_aberto {
            let py = h.saturating_sub(ALTURA_RODAPE + 112);
            desenhar_cartao_aero_y8(&mut self.buffer_y8, w, h, 14, py, w - 28, 102, 20, 0xF8, 0xE0, 0x22);
            let presets = ["0% Off", "Luz -", "15%", "50%", "100%", "Luz +"];
            let pw = (w - 44) / presets.len();
            for (i, rot) in presets.iter().enumerate() {
                let x = 22 + i * pw;
                desenhar_pilula_y8(&mut self.buffer_y8, w, h, x + 6, py + 16, pw - 12, 70, i == 0, rot, "");
            }
        }

        // Overlay opcional: Menu de Toque Longo em Cartão Aero arredondado
        if let Some(ref nome_sel) = self.menu_livro_longo {
            let mx = 96;
            let my = 310;
            let mw = w - 192;
            let mh = 730;
            desenhar_cartao_aero_y8(&mut self.buffer_y8, w, h, mx, my, mw, mh, 24, 0xFF, 0xEE, 0x11);
            desenhar_degrade_arredondado_y8(&mut self.buffer_y8, w, h, mx + 4, my + 4, mw - 8, 86, 20, 0x36, 0x10);
            desenhar_texto_centralizado_y8(
                &mut self.buffer_y8,
                w,
                h,
                mx + 16,
                my + 4,
                mw - 32,
                86,
                nome_sel,
                3,
                0xFF,
            );

            let opcoes = [
                "1. Abrir Livro (KOReader)",
                "2. Marcar Lido / Nao Lido",
                "3. Alterar Colecao",
                "4. Excluir Livro do Kindle",
                "5. Fechar Menu",
            ];
            for (i, op) in opcoes.iter().enumerate() {
                let oy = my + 106 + i * 118;
                desenhar_pilula_y8(
                    &mut self.buffer_y8,
                    w,
                    h,
                    mx + 26,
                    oy + 10,
                    mw - 52,
                    92,
                    i == 0,
                    op,
                    "",
                );
            }
        }

        // 3. Rodapé moderno com 6 botões Pílula Aero grandes (escala 3 no título + escala 2 no subtítulo)
        let y_rodape = h.saturating_sub(ALTURA_RODAPE);
        desenhar_degrade_arredondado_y8(&mut self.buffer_y8, w, h, 0, y_rodape, w, ALTURA_RODAPE, 0, 0xE6, 0xD6);
        let ordem_txt = self.estado_bib.ordenacao.rotulo();
        let luz_sub = format!("{}%", brilho_pct);
        let botoes = [
            ("< Ant", "", false),
            ("Prox>", "", false),
            ("Luz", luz_sub.as_str(), self.painel_brilho_aberto),
            ("Ordem", ordem_txt, false),
            ("WiFi", aviao_txt, false),
            ("Config", "", true),
        ];
        let larg_btn = (w - 16) / botoes.len();
        for (i, (linha1, linha2, destaque)) in botoes.iter().enumerate() {
            let x = 8 + i * larg_btn;
            desenhar_pilula_y8(
                &mut self.buffer_y8,
                w,
                h,
                x + 4,
                y_rodape + 18,
                larg_btn - 8,
                116,
                *destaque,
                linha1,
                linha2,
            );
        }

        if self.config_ui.modo_escuro {
            inverter_buffer_y8(&mut self.buffer_y8);
        }

        self.ultimo_render_ms = t0.elapsed().as_secs_f64() * 1000.0;
    }

    pub fn decodificar_toque(&self, x: i32, y: i32) -> AcaoShell {
        self.decodificar_toque_com_duracao(x, y, 0)
    }

    pub fn decodificar_toque_com_duracao(&self, x: i32, y: i32, duracao_ms: u64) -> AcaoShell {
        if self.modo_seletor_boot {
            if y >= 220 && y < 780 {
                // Metade superior -> Interface Otimizada (Rust OS)
                return AcaoShell::Nenhuma; // tratado em processar_seletor_boot
            }
            if y >= 780 {
                return AcaoShell::VoltarAmazon;
            }
            return AcaoShell::Nenhuma;
        }
        if self.bloqueio_ui.ativo {
            return AcaoShell::ToqueBloqueio(x, y);
        }
        if self.modo_busca_aberto {
            return AcaoShell::ToqueBusca(x, y);
        }
        if self.modo_wifi_aberto {
            return AcaoShell::ToqueWifi(x, y);
        }
        if self.modo_config_aberto {
            return AcaoShell::ToqueConfig(x, y);
        }
        if self.menu_livro_longo.is_some() {
            return AcaoShell::ToqueMenuLivro(x, y);
        }
        let w = self.largura as i32;
        let h = self.altura as i32;
        let y_rodape = h - ALTURA_RODAPE as i32;

        // Botões rápidos no cabeçalho da Biblioteca: [Lista/Grade] e [Buscar/Limpar]
        if y < ALTURA_CABECALHO as i32 {
            if x >= w - 190 {
                return if self.filtro_busca.is_empty() {
                    AcaoShell::AbrirPesquisa
                } else {
                    AcaoShell::LimparPesquisa
                };
            }
            if x >= w - 370 {
                return AcaoShell::AlternarVisualizacaoRapida;
            }
            return AcaoShell::Nenhuma;
        }

        if self.painel_brilho_aberto && y >= y_rodape - 116 && y < y_rodape {
            return AcaoShell::ToquePainelBrilho(x);
        }

        if y >= y_rodape {
            let col = ((x.clamp(0, w - 1) * 6) / w.max(1)).clamp(0, 5);
            return match col {
                0 => AcaoShell::PaginaAnterior,
                1 => AcaoShell::ProximaPagina,
                2 => AcaoShell::AlternarPainelBrilho,
                3 => AcaoShell::CiclarOrdenacaoRapida,
                4 => AcaoShell::AbrirGerenciadorWifi,
                _ => AcaoShell::AbrirConfiguracoes,
            };
        }

        let area_y0 = (ALTURA_CABECALHO + 12) as i32;
        if y >= area_y0 && y < y_rodape {
            let area_h = (h - ALTURA_CABECALHO as i32 - ALTURA_RODAPE as i32 - 20).max(1);
            let por_pag = self.itens_por_pagina();
            let slot = if self.estado_bib.visualizacao == ModoVisualizacao::ListaCompacta {
                let alt_item = (area_h / por_pag as i32).max(60);
                ((y - area_y0) / alt_item).min(por_pag as i32 - 1) as usize
            } else {
                let cel_w = (w / COLS_GRADE as i32).max(1);
                let cel_h = (area_h / LINHAS_GRADE as i32).max(1);
                let col = (x.clamp(0, w - 1) / cel_w).min(COLS_GRADE as i32 - 1) as usize;
                let lin = ((y - area_y0) / cel_h).min(LINHAS_GRADE as i32 - 1) as usize;
                lin * COLS_GRADE + col
            };
            let pos = self.pagina_atual * por_pag + slot;
            if let Some(&idx_cat) = self.indices_visiveis.get(pos) {
                if let Some(livro) = self.catalogo.livros.get(idx_cat) {
                    if duracao_ms >= 700 {
                        return AcaoShell::MenuLivroLongo(livro.arquivo.clone());
                    }
                    return AcaoShell::AbrirLivro(self.diretorio_livros.join(&livro.arquivo));
                }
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
                        self.x_toque = self.calibracao.mapear_x(ev.valor, self.largura);
                    }
                    ABS_Y | ABS_MT_POSITION_Y => {
                        self.y_toque = self.calibracao.mapear_y(ev.valor, self.altura);
                    }
                    ABS_MT_TRACKING_ID => {
                        if ev.valor >= 0 {
                            self.toque_ativo = true;
                            self.inicio_toque_ms = ev.timestamp_ms;
                        } else if self.toque_ativo {
                            self.toque_ativo = false;
                            if ev.timestamp_ms.saturating_sub(self.ultimo_toque_ms) >= 120 {
                                self.ultimo_toque_ms = ev.timestamp_ms;
                                let dur = ev.timestamp_ms.saturating_sub(self.inicio_toque_ms);
                                acao_final = self.decodificar_toque_com_duracao(self.x_toque, self.y_toque, dur);
                            }
                        }
                    }
                    _ => {}
                },
                EV_SW => {
                    if ev.codigo == SW_LID && ev.valor == 1 {
                        acao_final = AcaoShell::EntrarRepouso;
                    }
                }
                EV_KEY => {
                    if ev.codigo == KEY_POWER {
                        // Janela monotônica de proteção pós-resume (2s): ignora qualquer
                        // evento residual do aperto Power que acordou o Kindle.
                        if let Some(ate) = self.ignorar_power_ate {
                            if Instant::now() < ate {
                                self.power_press_ms = None;
                                continue;
                            }
                            self.ignorar_power_ate = None;
                        }
                        if ev.valor == 1 {
                            if self.power_press_ms.is_none() {
                                self.power_press_ms = Some(ev.timestamp_ms);
                            }
                        } else if ev.valor == 0 {
                            // CRÍTICO: só age se houve `valor == 1` ANTES já acordado!
                            // Soltura órfã (`power_press_ms == None`) vinda do despertar é ignorada.
                            let Some(t0) = self.power_press_ms.take() else {
                                continue;
                            };
                            if ev.timestamp_ms.saturating_sub(self.ultimo_power_ms) < 800 {
                                continue;
                            }
                            self.ultimo_power_ms = ev.timestamp_ms;
                            let dur = ev.timestamp_ms.saturating_sub(t0);
                            if dur >= 2000 {
                                acao_final = AcaoShell::MenuEnergiaPower;
                            } else {
                                acao_final = AcaoShell::EntrarRepouso;
                            }
                        }
                    } else if ev.codigo == BTN_TOUCH {
                        if ev.valor == 1 {
                            self.toque_ativo = true;
                            self.inicio_toque_ms = ev.timestamp_ms;
                        } else if ev.valor == 0 && self.toque_ativo {
                            self.toque_ativo = false;
                            if ev.timestamp_ms.saturating_sub(self.ultimo_toque_ms) >= 120 {
                                self.ultimo_toque_ms = ev.timestamp_ms;
                                let dur = ev.timestamp_ms.saturating_sub(self.inicio_toque_ms);
                                acao_final = self.decodificar_toque_com_duracao(self.x_toque, self.y_toque, dur);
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
                    self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaParcial)?;
                }
                Ok(())
            }
            AcaoShell::ProximaPagina => {
                if self.pagina_atual + 1 < self.total_paginas() {
                    self.pagina_atual += 1;
                    self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaParcial)?;
                }
                Ok(())
            }
            AcaoShell::AlternarPainelBrilho => {
                self.painel_brilho_aberto = !self.painel_brilho_aberto;
                self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
            }
            AcaoShell::ToquePainelBrilho(tx) => {
                let col = ((tx.clamp(0, self.largura as i32 - 1) * 6) / (self.largura as i32).max(1)).clamp(0, 5);
                if !modo_simulacao {
                    let (_, max) = ler_brilho_atual();
                    match col {
                        0 => definir_brilho_absoluto(0),
                        1 => ajustar_brilho(-128),
                        2 => definir_brilho_absoluto((max * 15) / 100),
                        3 => definir_brilho_absoluto(max / 2),
                        4 => definir_brilho_absoluto(max),
                        _ => ajustar_brilho(128),
                    }
                }
                self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
            }
            AcaoShell::CiclarOrdenacaoRapida => {
                self.estado_bib.ordenacao = self.estado_bib.ordenacao.proxima();
                if !modo_simulacao {
                    self.estado_bib.salvar_atomico();
                }
                self.atualizar_lista_visivel();
                self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaParcial)
            }
            AcaoShell::AlternarVisualizacaoRapida => {
                self.estado_bib.visualizacao = match self.estado_bib.visualizacao {
                    ModoVisualizacao::Grade3x3 => ModoVisualizacao::ListaCompacta,
                    ModoVisualizacao::ListaCompacta => ModoVisualizacao::Grade3x3,
                };
                if !modo_simulacao {
                    self.estado_bib.salvar_atomico();
                }
                self.pagina_atual = 0;
                self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
            }
            AcaoShell::AbrirPesquisa => {
                self.modo_busca_aberto = true;
                self.busca_ui.atualizar_resultados(&self.catalogo.livros);
                self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
            }
            AcaoShell::LimparPesquisa => {
                self.filtro_busca.clear();
                self.busca_ui.limpar();
                self.pagina_atual = 0;
                self.atualizar_lista_visivel();
                self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
            }
            AcaoShell::ToqueBusca(tx, ty) => {
                match self
                    .busca_ui
                    .processar_toque(tx, ty, self.largura, self.altura, &self.catalogo.livros)
                {
                    ResultadoAcaoBusca::Continuar => Ok(()),
                    ResultadoAcaoBusca::RedesenharDu => {
                        self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
                    }
                    ResultadoAcaoBusca::RedesenharGc16 => {
                        self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
                    }
                    ResultadoAcaoBusca::AbrirLivro(nome) => {
                        self.modo_busca_aberto = false;
                        let cam = self.diretorio_livros.join(&nome);
                        self.executar_acao(fb, AcaoShell::AbrirLivro(cam), modo_simulacao)
                    }
                    ResultadoAcaoBusca::AplicarFiltroBiblioteca(termo) => {
                        self.modo_busca_aberto = false;
                        self.filtro_busca = termo;
                        self.pagina_atual = 0;
                        self.atualizar_lista_visivel();
                        self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
                    }
                    ResultadoAcaoBusca::Fechar => {
                        self.modo_busca_aberto = false;
                        self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
                    }
                }
            }
            AcaoShell::MenuLivroLongo(nome) => {
                self.menu_livro_longo = Some(nome);
                self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
            }
            AcaoShell::ToqueMenuLivro(_tx, ty) => {
                let Some(nome) = self.menu_livro_longo.take() else {
                    return Ok(());
                };
                let idx_op = if ty >= 424 { ((ty - 424) / 120) as usize } else { 4 };
                match idx_op {
                    0 => {
                        let cam = self.diretorio_livros.join(&nome);
                        return self.executar_acao(fb, AcaoShell::AbrirLivro(cam), modo_simulacao);
                    }
                    1 => {
                        self.estado_bib.alternar_lido(&nome);
                        if !modo_simulacao {
                            self.estado_bib.salvar_atomico();
                        }
                        self.atualizar_lista_visivel();
                    }
                    2 => {
                        self.estado_bib.ciclar_colecao(&nome);
                        if !modo_simulacao {
                            self.estado_bib.salvar_atomico();
                        }
                    }
                    3 => {
                        if !modo_simulacao {
                            let _ = fs::remove_file(self.diretorio_livros.join(&nome));
                        }
                        if let Ok(novo_cat) = indexar_biblioteca_rapida(&self.diretorio_livros) {
                            self.catalogo = novo_cat;
                            self.atualizar_lista_visivel();
                        }
                    }
                    _ => {}
                }
                self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
            }
            AcaoShell::ToqueBloqueio(tx, ty) => {
                match self.bloqueio_ui.processar_toque(
                    tx,
                    ty,
                    self.largura,
                    self.altura,
                    modo_simulacao,
                ) {
                    ResultadoBloqueio::Continuar => Ok(()),
                    ResultadoBloqueio::RedesenharDu => {
                        self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
                    }
                    ResultadoBloqueio::Desbloqueado => {
                        self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
                    }
                    ResultadoBloqueio::VoltarAmazon => {
                        self.encerrado = true;
                        Ok(())
                    }
                }
            }
            AcaoShell::AbrirConfiguracoes => {
                self.modo_config_aberto = true;
                self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
            }
            AcaoShell::ToqueConfig(tx, ty) => {
                match self.config_ui.processar_toque(
                    tx,
                    ty,
                    self.largura,
                    self.altura,
                    &self.diretorio_livros,
                    modo_simulacao,
                ) {
                    ResultadoConfig::Continuar => Ok(()),
                    ResultadoConfig::RedesenharDu => {
                        self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
                    }
                    ResultadoConfig::RedesenharGc16 | ResultadoConfig::AlternarModoEscuro => {
                        self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
                    }
                    ResultadoConfig::AlternarEconomiaExtrema => {
                        let novo_perfil = self.estado_bib.perfil_desempenho.proximo();
                        self.estado_bib.perfil_desempenho = novo_perfil;
                        self.estado_bib.economia_extrema =
                            novo_perfil == PerfilDesempenho::UltraEconomico;
                        match novo_perfil {
                            PerfilDesempenho::UltraEconomico => {
                                self.timeout_tela_min = 5;
                                self.estado_bib.refresh_cada_n = 12;
                                if !modo_simulacao {
                                    salvar_timeout_tela_min(5);
                                    aplicar_timeout_tela_powerd(5);
                                    sincronizar_timeout_koreader(5);
                                    aplicar_perfil_desempenho(novo_perfil);
                                }
                            }
                            PerfilDesempenho::Balanceado => {
                                self.timeout_tela_min = TIMEOUT_TELA_PADRAO_MIN;
                                self.estado_bib.refresh_cada_n = 6;
                                if !modo_simulacao {
                                    salvar_timeout_tela_min(TIMEOUT_TELA_PADRAO_MIN);
                                    aplicar_timeout_tela_powerd(TIMEOUT_TELA_PADRAO_MIN);
                                    sincronizar_timeout_koreader(TIMEOUT_TELA_PADRAO_MIN);
                                    aplicar_perfil_desempenho(novo_perfil);
                                }
                            }
                            PerfilDesempenho::Ultrarrapido => {
                                self.estado_bib.refresh_cada_n = 6;
                                if !modo_simulacao {
                                    aplicar_perfil_desempenho(novo_perfil);
                                }
                            }
                        }
                        self.config_ui.status_msg = novo_perfil.descricao().to_string();
                        if !modo_simulacao {
                            self.estado_bib.salvar_atomico();
                        }
                        self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
                    }
                    ResultadoConfig::CiclarVisualizacao => {
                        self.estado_bib.visualizacao = match self.estado_bib.visualizacao {
                            ModoVisualizacao::Grade3x3 => ModoVisualizacao::ListaCompacta,
                            ModoVisualizacao::ListaCompacta => ModoVisualizacao::Grade3x3,
                        };
                        if !modo_simulacao {
                            self.estado_bib.salvar_atomico();
                        }
                        self.pagina_atual = 0;
                        self.config_ui.status_msg = "Modo de visualizacao alterado.".to_string();
                        self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
                    }
                    ResultadoConfig::CiclarOrdenacao => {
                        self.estado_bib.ordenacao = self.estado_bib.ordenacao.proxima();
                        if !modo_simulacao {
                            self.estado_bib.salvar_atomico();
                        }
                        self.atualizar_lista_visivel();
                        self.config_ui.status_msg = format!("Ordem: {}.", self.estado_bib.ordenacao.rotulo_completo());
                        self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
                    }
                    ResultadoConfig::ReindexarBiblioteca => {
                        if let Ok(novo_cat) = indexar_biblioteca_rapida(&self.diretorio_livros) {
                            let ms = novo_cat.tempo_ms;
                            let n = novo_cat.total_livros;
                            self.catalogo = novo_cat;
                            self.atualizar_lista_visivel();
                            self.config_ui.status_msg = format!("Biblioteca atualizada: {n} livros em {ms:.0} ms.");
                        }
                        self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
                    }
                    ResultadoConfig::CiclarTempoTela => {
                        let pos = OPCOES_TIMEOUT_MIN
                            .iter()
                            .position(|&m| m == self.timeout_tela_min)
                            .unwrap_or(1);
                        let prox = OPCOES_TIMEOUT_MIN[(pos + 1) % OPCOES_TIMEOUT_MIN.len()];
                        self.timeout_tela_min = prox;
                        if !modo_simulacao {
                            salvar_timeout_tela_min(prox);
                            aplicar_timeout_tela_powerd(prox);
                            sincronizar_timeout_koreader(prox);
                        }
                        self.config_ui.status_msg = format!("Tempo de tela alterado para {prox} minutos.");
                        self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
                    }
                    ResultadoConfig::IniciarAlteracaoSenha => {
                        self.modo_config_aberto = false;
                        self.bloqueio_ui.ativo = true;
                        self.bloqueio_ui.modo = ModoBloqueio::DefinirNovaSenha;
                        self.bloqueio_ui.digitado.clear();
                        self.bloqueio_ui.mensagem = "Defina sua NOVA senha (min. 4 digitos)".to_string();
                        self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
                    }
                    ResultadoConfig::SuspenderAgora => {
                        self.modo_config_aberto = false;
                        self.executar_acao(fb, AcaoShell::EntrarRepouso, modo_simulacao)
                    }
                    ResultadoConfig::VoltarBiblioteca => {
                        self.modo_config_aberto = false;
                        self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
                    }
                    ResultadoConfig::VoltarAmazon => {
                        self.encerrado = true;
                        Ok(())
                    }
                }
            }
            AcaoShell::AbrirGerenciadorWifi => {
                self.modo_wifi_aberto = true;
                self.wifi_ui.atualizar_estado_e_escanear(modo_simulacao);
                self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
            }
            AcaoShell::ToqueWifi(tx, ty) => {
                let res = self.wifi_ui.processar_toque(
                    tx,
                    ty,
                    self.largura,
                    self.altura,
                    modo_simulacao,
                );
                match res {
                    ResultadoAcaoWifi::Continuar => Ok(()),
                    ResultadoAcaoWifi::RedesenharDu => {
                        self.apresentar(fb, ModoWaveformEpdc::DuRapidoMenu)
                    }
                    ResultadoAcaoWifi::RedesenharGc16 => {
                        self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
                    }
                    ResultadoAcaoWifi::VoltarBiblioteca => {
                        self.modo_wifi_aberto = false;
                        self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
                    }
                }
            }
            AcaoShell::EntrarRepouso => {
                if !modo_simulacao {
                    let capa_atual = self
                        .estado_bib
                        .ultimo_livro
                        .as_deref()
                        .and_then(|nome| self.cache_capas_ram.get(&fnv1a64(nome)))
                        .map(Vec::as_slice);
                    entrar_repouso_nativo_pw4(
                        fb,
                        &mut self.buffer_y8,
                        self.largura,
                        self.altura,
                        capa_atual,
                        self.estado_bib.perfil_desempenho,
                    );
                    self.resetar_estado_entrada_pos_resume();
                    self.modo_config_aberto = false;
                    self.modo_wifi_aberto = false;
                    self.painel_brilho_aberto = false;
                    self.menu_livro_longo = None;
                    self.acordou_de_repouso = true;
                    self.bloqueio_ui = EstadoBloqueioUi::detectar();
                }
                self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
            }
            AcaoShell::MenuEnergiaPower => {
                self.bloqueio_ui.ativo = false;
                self.modo_wifi_aberto = false;
                self.modo_config_aberto = true;
                self.config_ui.tela = crate::config_ui::TelaConfig::ConfirmarReinicio;
                self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
            }
            AcaoShell::VoltarAmazon => {
                self.encerrado = true;
                Ok(())
            }
            AcaoShell::AbrirLivro(caminho) => {
                if let Some(nome) = caminho.file_name().and_then(|n| n.to_str()) {
                    // Se já temos última página registrada, garante que o .sdr do KOReader abrirá nela
                    if !modo_simulacao {
                        if let Some(pag) = self
                            .estado_bib
                            .livros
                            .get(nome)
                            .and_then(|m| m.ultima_pagina)
                        {
                            sincronizar_ultima_pagina_no_sdr(&self.diretorio_livros, nome, pag);
                        }
                    }
                    self.estado_bib.registrar_abertura(nome);
                    if !modo_simulacao {
                        self.estado_bib.salvar_atomico();
                    }
                }
                if !modo_simulacao {
                    abrir_livro_koreader(&caminho, self.estado_bib.perfil_desempenho);
                    // Marca retorno do KOReader para descartar 100% dos toques acumulados
                    // no ring-buffer /dev/input/event2 durante a leitura (evita loop de reabertura!)
                    self.voltou_do_koreader = true;
                    self.resetar_estado_entrada_pos_resume();
                    // Garante flush imediato no FAT32 (/mnt/us) para nunca perder a última página salva
                    let _ = Command::new("sync")
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    if let Some(nome) = caminho.file_name().and_then(|n| n.to_str()) {
                        if let Some(pct) = ler_progresso_koreader(&self.diretorio_livros, nome) {
                            self.progresso_cache.insert(nome.to_string(), pct);
                        }
                        if let Some((pag, tot)) =
                            ler_ultima_pagina_koreader(&self.diretorio_livros, nome)
                        {
                            self.estado_bib.registrar_ultima_pagina(nome, pag, tot);
                            self.estado_bib.salvar_atomico();
                        }
                    }
                }
                self.atualizar_lista_visivel();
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

    /// Chamado quando `com.lab126.powerd` emite `goingToScreenSaver`:
    /// desenha o protetor de tela (capa 3x do último livro ou aviso Aero) no framebuffer.
    pub fn desenhar_protetor_tela_repouso(&mut self, fb: &mut DispositivoEpdcFb) {
        let capa_atual = self
            .estado_bib
            .ultimo_livro
            .as_deref()
            .and_then(|nome| self.cache_capas_ram.get(&fnv1a64(nome)))
            .map(Vec::as_slice);
        desenhar_tela_repouso_no_buffer(
            fb,
            &mut self.buffer_y8,
            self.largura,
            self.altura,
            capa_atual,
        );
    }

    /// Chamado quando `com.lab126.powerd` emite `outOfScreenSaver`:
    /// garante `/proc/touch` destravado, zera estado transitório de toque, ativa a Tela de Senha
    /// e redesenha a tela completa em GC16.
    pub fn acordar_de_repouso(&mut self, fb: &mut DispositivoEpdcFb) -> Result<(), String> {
        garantir_touch_destravado();
        self.resetar_estado_entrada_pos_resume();
        self.modo_config_aberto = false;
        self.modo_wifi_aberto = false;
        self.painel_brilho_aberto = false;
        self.menu_livro_longo = None;
        self.bloqueio_ui = EstadoBloqueioUi::detectar();
        self.apresentar(fb, ModoWaveformEpdc::Gc16PaginaCompleta)
    }
}

/// Tela inicial moderna Aero de escolha exclusiva ao ligar/reiniciar o Kindle.
pub fn desenhar_tela_seletor_boot(buf: &mut [u8], w: usize, h: usize) {
    desenhar_degrade_arredondado_y8(buf, w, h, 0, 0, w, h, 0, 0xFA, 0xE2);
    desenhar_cartao_aero_y8(buf, w, h, 24, 24, w - 48, 140, 26, 0x36, 0x0E, 0x00);
    desenhar_texto_centralizado_y8(buf, w, h, 36, 38, w - 72, 48, "KINDLE PW4 - ESCOLHA A INTERFACE", 3, 0xFF);
    desenhar_texto_centralizado_y8(
        buf,
        w,
        h,
        36,
        98,
        w - 72,
        40,
        "Apenas a interface selecionada sera carregada",
        2,
        0xDD,
    );

    let m = 64;
    let cw = w - m * 2;
    // Cartão 1 (Destaque Aero escuro -> Rust OS)
    desenhar_cartao_aero_y8(buf, w, h, m, 224, cw, 500, 28, 0x34, 0x12, 0x00);
    desenhar_texto_centralizado_y8(buf, w, h, m + 20, 296, cw - 40, 60, "1. INTERFACE OTIMIZADA", 4, 0xFF);
    desenhar_texto_centralizado_y8(buf, w, h, m + 20, 380, cw - 40, 48, "(KINDLE RUST OS)", 3, 0xE0);
    desenhar_texto_centralizado_y8(
        buf,
        w,
        h,
        m + 24,
        468,
        cw - 48,
        40,
        "Ultra-rapida | Maxima bateria | Encerra Amazon",
        2,
        0xDD,
    );
    desenhar_retangulo_arredondado_y8(buf, w, h, m + 180, 576, cw - 360, 78, 39, 0xFF);
    desenhar_texto_centralizado_y8(buf, w, h, m + 180, 576, cw - 360, 78, "ENTRAR NO RUST OS", 2, 0x00);

    // Cartão 2 (Aero claro -> Amazon)
    desenhar_cartao_aero_y8(buf, w, h, m, 800, cw, 500, 28, 0xFF, 0xE6, 0x33);
    desenhar_texto_centralizado_y8(buf, w, h, m + 20, 880, cw - 40, 60, "2. INTERFACE AMAZON", 4, 0x00);
    desenhar_texto_centralizado_y8(buf, w, h, m + 20, 964, cw - 40, 48, "(PADRAO DE FABRICA)", 3, 0x33);
    desenhar_texto_centralizado_y8(
        buf,
        w,
        h,
        m + 24,
        1052,
        cw - 48,
        40,
        "Encerra a interface Rust e carrega a Amazon",
        2,
        0x44,
    );
    desenhar_pilula_y8(buf, w, h, m + 180, 1156, cw - 360, 78, false, "ENTRAR NA AMAZON", "");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_grade_3x3_decodifica_6_botoes_wifi_e_config_com_modo_escuro() {
        let tmp = std::env::temp_dir().join("teste_shell_6_botoes_cfg");
        let _ = fs::create_dir_all(&tmp);
        fs::write(tmp.join("livro_teste.pdf"), b"%PDF-1.4\n%%EOF").unwrap();

        let mut fb = DispositivoEpdcFb::novo_simulado();
        let mut shell = EstadoShellFb::iniciar(&tmp, fb.largura(), fb.altura()).unwrap();
        shell.bloqueio_ui.ativo = false;
        assert_eq!(shell.timeout_tela_min, 10);
        shell.apresentar(&mut fb, ModoWaveformEpdc::Gc16PaginaCompleta).unwrap();
        assert!(matches!(shell.decodificar_toque(80, 1400), AcaoShell::PaginaAnterior));
        assert!(matches!(shell.decodificar_toque(800, 1400), AcaoShell::AbrirGerenciadorWifi));
        assert!(matches!(shell.decodificar_toque(980, 1400), AcaoShell::AbrirConfiguracoes));

        // Abre Config: Cartão 1 (y=180) = Modo Escuro exclusivo | Cartão 2 (y=340) = Perfil exclusivo
        shell.executar_acao(&mut fb, AcaoShell::AbrirConfiguracoes, true).unwrap();
        assert!(shell.modo_config_aberto);
        let acao = shell.decodificar_toque(500, 180);
        shell.executar_acao(&mut fb, acao, true).unwrap();
        assert!(shell.config_ui.modo_escuro);

        assert_eq!(shell.estado_bib.perfil_desempenho, PerfilDesempenho::Balanceado);

        // Soltura órfã de KEY_POWER (sem valor==1 prévio) NUNCA pode re-suspender o Kindle!
        let ev_orfao = [EventoEvdevBruto {
            timestamp_ms: 5000,
            tipo: EV_KEY,
            codigo: KEY_POWER,
            valor: 0,
        }];
        assert!(matches!(shell.processar_rajada_evdev(&ev_orfao), AcaoShell::Nenhuma));
        let acao_p1 = shell.decodificar_toque(500, 340);
        shell.executar_acao(&mut fb, acao_p1, true).unwrap();
        assert_eq!(shell.estado_bib.perfil_desempenho, PerfilDesempenho::Ultrarrapido);
        let acao_p2 = shell.decodificar_toque(500, 340);
        shell.executar_acao(&mut fb, acao_p2, true).unwrap();
        assert_eq!(shell.estado_bib.perfil_desempenho, PerfilDesempenho::UltraEconomico);
        let acao_p3 = shell.decodificar_toque(500, 340);
        shell.executar_acao(&mut fb, acao_p3, true).unwrap();
        assert_eq!(shell.estado_bib.perfil_desempenho, PerfilDesempenho::Balanceado);

        // Soltura órfã de KEY_POWER (sem valor==1 prévio) NUNCA pode re-suspender o Kindle!
        let ev_orfao = [EventoEvdevBruto {
            timestamp_ms: 5000,
            tipo: EV_KEY,
            codigo: KEY_POWER,
            valor: 0,
        }];
        assert!(matches!(shell.processar_rajada_evdev(&ev_orfao), AcaoShell::Nenhuma));

        let _ = fs::remove_dir_all(&tmp);
    }
}
