//! Painel de Configurações Nativo em Rust direto sobre `/dev/fb0` (Kindle PW4).
//!
//! Agrupa todas as opções úteis do aparelho sem poluir a barra inferior da Biblioteca:
//! 1. Modo Escuro (inversão de pixels Y8, persistente);
//! 2. Tempo de Inércia da Tela (5/10/15/30/60 min, padrão 10 min, sincronizado com KOReader);
//! 3. Controle a Distância KRPC (ON/OFF sob demanda + IP atual);
//! 4. Alterar ou Desativar Senha (PIN);
//! 5. Sobre o Dispositivo (Saúde Li-Po, temperatura, RAM, disco livre, IP Wi-Fi);
//! 6. Suspender Tela (Deep Sleep) / Reiniciar Kindle;
//! 7. Voltar para Interface Original da Amazon.

use crate::tipografia::desenhar_texto_utf8_y8;
use crate::ui_moderna::{
    desenhar_cartao_aero_y8, desenhar_degrade_arredondado_y8, desenhar_pilula_y8,
    desenhar_texto_centralizado_y8, desenhar_texto_limitado_y8, desenhar_toggle_aero_y8,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FLAG_MODO_ESCURO: &str = "/var/local/kindle-controle/modo_escuro.flag";
const FLAG_SENHA_AMAZON: &str = "/var/local/system/userpasswdenabled";
const ARQ_PIN_SHELL: &str = "/var/local/kindle-controle/pin_shell.sha256";
const LUA_KOREADER: &str = "/mnt/us/koreader/settings.reader.lua";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelaConfig {
    Menu,
    SobreDispositivo,
    DestaquesNotas,
    ConfirmarReinicio,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultadoConfig {
    Continuar,
    RedesenharDu,
    RedesenharGc16,
    CiclarTempoTela,
    AlternarModoEscuro,
    AlternarEconomiaExtrema,
    CiclarVisualizacao,
    CiclarOrdenacao,
    ReindexarBiblioteca,
    IniciarAlteracaoSenha,
    SuspenderAgora,
    VoltarBiblioteca,
    VoltarAmazon,
}

pub struct EstadoConfigUi {
    pub tela: TelaConfig,
    pub modo_escuro: bool,
    pub status_msg: String,
    pub notas: Vec<String>,
    pub pag_notas: usize,
    pub pag_menu: usize,
}

impl Default for EstadoConfigUi {
    fn default() -> Self {
        Self::carregar()
    }
}

impl EstadoConfigUi {
    pub fn carregar() -> Self {
        Self {
            tela: TelaConfig::Menu,
            modo_escuro: Path::new(FLAG_MODO_ESCURO).exists(),
            status_msg: "Cada opcao possui seu proprio cartao exclusivo.".to_string(),
            notas: Vec::new(),
            pag_notas: 0,
            pag_menu: 0,
        }
    }

    pub fn alternar_modo_escuro(&mut self, modo_simulacao: bool) {
        self.modo_escuro = !self.modo_escuro;
        if !modo_simulacao {
            if self.modo_escuro {
                if let Some(dir) = Path::new(FLAG_MODO_ESCURO).parent() {
                    let _ = fs::create_dir_all(dir);
                }
                let _ = fs::write(FLAG_MODO_ESCURO, b"1\n");
            } else {
                let _ = fs::remove_file(FLAG_MODO_ESCURO);
            }
        }
        self.status_msg = if self.modo_escuro {
            "Modo Escuro ATIVADO.".to_string()
        } else {
            "Modo Claro ATIVADO.".to_string()
        };
    }

    pub fn desenhar(
        &self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        timeout_min: u32,
        perfil_rotulo: &str,
        ordem_rotulo: &str,
        eh_grade: bool,
    ) {
        buf.fill(0xFF);
        match self.tela {
            TelaConfig::Menu => {
                self.desenhar_menu(buf, w, h, timeout_min, perfil_rotulo, ordem_rotulo, eh_grade)
            }
            TelaConfig::SobreDispositivo => self.desenhar_sobre(buf, w, h),
            TelaConfig::DestaquesNotas => self.desenhar_notas(buf, w, h),
            TelaConfig::ConfirmarReinicio => self.desenhar_confirmar_reinicio(buf, w, h),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn desenhar_menu(
        &self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        timeout_min: u32,
        perfil_rotulo: &str,
        ordem_rotulo: &str,
        eh_grade: bool,
    ) {
        desenhar_degrade_arredondado_y8(buf, w, h, 0, 0, w, h, 0, 0xF8, 0xE6);
        desenhar_cartao_aero_y8(buf, w, h, 18, 10, w - 36, 102, 22, 0x36, 0x10, 0x00);
        let cab_tit = format!("CONFIGURACOES ({}/2)", self.pag_menu + 1);
        desenhar_texto_limitado_y8(buf, w, h, 42, 24, w - 84, &cab_tit, 3, 0xFF);
        desenhar_texto_limitado_y8(buf, w, h, 42, 68, w - 84, &self.status_msg, 2, 0xE0);

        let remoto_on = controle_remoto_ativo();
        let ip = if remoto_on {
            obter_ip_wlan0().unwrap_or_else(|| "sem IP".to_string())
        } else {
            "desligado (0% CPU)".to_string()
        };
        let senha_ativa = Path::new(FLAG_SENHA_AMAZON).exists() || Path::new(ARQ_PIN_SHELL).exists();

        // 13 abas/cartões exclusivos (1 função por cartão, zero mistura esquerda/direita)
        // Página 1 (itens 0..7) | Página 2 (itens 7..13)
        let todos: Vec<(String, String, Option<bool>)> = vec![
            (
                "1. Modo Escuro".to_string(),
                "Inverte o tema da tela para leitura noturna".to_string(),
                Some(self.modo_escuro),
            ),
            (
                format!("2. Perfil: {perfil_rotulo}"),
                "Alterna: Ultra Economico / Balanceado / Ultrarrapido".to_string(),
                None,
            ),
            (
                format!(
                    "3. Visualizacao: {}",
                    if eh_grade { "Grade 3x3 (Capas)" } else { "Lista (Sem Icones)" }
                ),
                "Alterna entre Grade 3x3 com capas e Lista limpa".to_string(),
                None,
            ),
            (
                format!("4. Ordenacao: {ordem_rotulo}"),
                "Recentes, Data de envio, A-Z, Formato, Nao lidos, Lidos".to_string(),
                None,
            ),
            (
                format!("5. Tempo de Tela: {timeout_min} min"),
                "Cicla tempo antes do repouso (5/10/15/30/60 min)".to_string(),
                None,
            ),
            (
                format!("6. Controle Remoto ({ip})"),
                "Liga/desliga servidor KRPC sob demanda".to_string(),
                Some(remoto_on),
            ),
            (
                "7. Atualizar Biblioteca".to_string(),
                "Reindexa todos os livros da pasta documents agora".to_string(),
                None,
            ),
            (
                format!("8. Senha (PIN): {}", if senha_ativa { "ATIVA" } else { "INATIVA" }),
                "Alterar ou configurar a senha de bloqueio".to_string(),
                Some(senha_ativa),
            ),
            (
                "9. Destaques e Notas (Clippings)".to_string(),
                "Ler suas marcacoes salvas em My Clippings.txt".to_string(),
                None,
            ),
            (
                "10. Sobre o Dispositivo".to_string(),
                "Saude da bateria Li-Po, RAM livre, disco e IP".to_string(),
                None,
            ),
            (
                "11. Suspender Tela (Repouso)".to_string(),
                "Entra em repouso profundo economizando bateria".to_string(),
                None,
            ),
            (
                "12. Reiniciar Kindle".to_string(),
                "Reinicia o aparelho com seguranca".to_string(),
                None,
            ),
            (
                "13. Voltar para Interface da Amazon".to_string(),
                "Encerra Rust OS e restaura a interface padrao Amazon".to_string(),
                None,
            ),
        ];

        let por_pag = 7usize;
        let ini = self.pag_menu * por_pag;
        let fim = (ini + por_pag).min(todos.len());
        let y0 = 128usize;
        let alt = 164usize;
        for (slot, (tit, sub, toggle)) in todos[ini..fim].iter().enumerate() {
            let y = y0 + slot * alt;
            let card_h = alt - 16;
            desenhar_cartao_aero_y8(buf, w, h, 24, y + 6, w - 48, card_h, 20, 0xFF, 0xEE, 0x44);
            let max_txt_w = if toggle.is_some() {
                w.saturating_sub(212)
            } else {
                w.saturating_sub(92)
            };
            desenhar_texto_limitado_y8(buf, w, h, 46, y + 28, max_txt_w, tit, 3, 0x00);
            desenhar_texto_limitado_y8(buf, w, h, 46, y + 84, max_txt_w, sub, 2, 0x55);
            if let Some(ativo) = toggle {
                desenhar_toggle_aero_y8(buf, w, h, w - 154, y + 6 + (card_h - 46) / 2, *ativo);
            }
        }

        let y_rod = h.saturating_sub(140);
        let bw = (w - 48) / 3;
        desenhar_pilula_y8(buf, w, h, 24, y_rod + 20, bw - 12, 96, false, "< Pag 1", "");
        desenhar_pilula_y8(buf, w, h, 24 + bw + 6, y_rod + 20, bw - 12, 96, false, "Pag 2 >", "");
        desenhar_pilula_y8(buf, w, h, 24 + bw * 2 + 12, y_rod + 20, bw - 12, 96, true, "Voltar", "");
    }

    fn desenhar_notas(&self, buf: &mut [u8], w: usize, h: usize) {
        desenhar_degrade_arredondado_y8(buf, w, h, 0, 0, w, h, 0, 0xF8, 0xE6);
        desenhar_cartao_aero_y8(buf, w, h, 18, 10, w - 36, 102, 22, 0x36, 0x10, 0x00);
        desenhar_texto_utf8_y8(buf, w, h, 42, 24, "DESTAQUES E NOTAS (CLIPPINGS)", 3, 0xFF);
        let por_pag = 7usize;
        let total_pags = self.notas.len().div_ceil(por_pag).max(1);
        let sub = format!("{} marcacoes | Pagina {}/{}", self.notas.len(), self.pag_notas + 1, total_pags);
        desenhar_texto_utf8_y8(buf, w, h, 42, 68, &sub, 2, 0xE0);

        let ini = self.pag_notas * por_pag;
        let fim = (ini + por_pag).min(self.notas.len());
        for (slot, idx) in (ini..fim).enumerate() {
            let y = 132 + slot * 164;
            desenhar_cartao_aero_y8(buf, w, h, 24, y + 6, w - 48, 148, 18, 0xFF, 0xEE, 0x55);
            let txt = &self.notas[idx];
            let l1: String = txt.chars().take(60).collect();
            let l2: String = txt.chars().skip(60).take(60).collect();
            desenhar_texto_utf8_y8(buf, w, h, 42, y + 30, &l1, 2, 0x00);
            if !l2.is_empty() {
                desenhar_texto_utf8_y8(buf, w, h, 42, y + 78, &l2, 2, 0x33);
            }
        }

        let y_rod = h.saturating_sub(132);
        let bw = (w - 48) / 3;
        desenhar_pilula_y8(buf, w, h, 24, y_rod + 22, bw - 12, 86, false, "< Ant", "");
        desenhar_pilula_y8(buf, w, h, 24 + bw + 6, y_rod + 22, bw - 12, 86, false, "Prox >", "");
        desenhar_pilula_y8(buf, w, h, 24 + bw * 2 + 12, y_rod + 22, bw - 12, 86, true, "Voltar", "");
    }

    fn desenhar_sobre(&self, buf: &mut [u8], w: usize, h: usize) {
        desenhar_degrade_arredondado_y8(buf, w, h, 0, 0, w, h, 0, 0xF8, 0xE6);
        desenhar_cartao_aero_y8(buf, w, h, 18, 10, w - 36, 102, 22, 0x36, 0x10, 0x00);
        desenhar_texto_utf8_y8(buf, w, h, 42, 24, "SOBRE O DISPOSITIVO", 3, 0xFF);
        desenhar_texto_utf8_y8(buf, w, h, 42, 68, "Telemetria direta do hardware em tempo real", 2, 0xE0);

        desenhar_cartao_aero_y8(buf, w, h, 28, 144, w - 56, 620, 24, 0xFF, 0xEE, 0x44);
        let info = coletar_info_dispositivo();
        for (i, linha) in info.iter().enumerate() {
            desenhar_texto_utf8_y8(buf, w, h, 52, 184 + i * 74, linha, 2, 0x00);
        }

        let y_rod = h.saturating_sub(132);
        desenhar_pilula_y8(buf, w, h, 180, y_rod + 22, w - 360, 86, true, "< VOLTAR CONFIGURACOES", "");
    }

    fn desenhar_confirmar_reinicio(&self, buf: &mut [u8], w: usize, h: usize) {
        desenhar_degrade_arredondado_y8(buf, w, h, 0, 0, w, h, 0, 0xF8, 0xE6);
        desenhar_cartao_aero_y8(buf, w, h, 20, 16, w - 40, 118, 22, 0x36, 0x10, 0x00);
        desenhar_texto_utf8_y8(buf, w, h, 46, 36, "REINICIAR O KINDLE?", 3, 0xFF);
        desenhar_texto_utf8_y8(buf, w, h, 46, 84, "Nenhum arquivo sera apagado.", 2, 0xE0);
        desenhar_cartao_aero_y8(buf, w, h, 44, 340, w - 88, 220, 24, 0xFF, 0xEE, 0x44);
        desenhar_texto_centralizado_y8(
            buf,
            w,
            h,
            56,
            340,
            w - 112,
            220,
            "Toque em REINICIAR para reiniciar o aparelho agora.",
            2,
            0x00,
        );

        let y_rod = h.saturating_sub(148);
        let bw = (w - 48) / 2;
        desenhar_pilula_y8(buf, w, h, 24, y_rod + 26, bw - 12, 92, false, "CANCELAR", "");
        desenhar_pilula_y8(buf, w, h, 24 + bw + 12, y_rod + 26, bw - 12, 92, true, "REINICIAR", "");
    }

    pub fn processar_toque(
        &mut self,
        x: i32,
        y: i32,
        w: usize,
        h: usize,
        dir_livros: &Path,
        modo_simulacao: bool,
    ) -> ResultadoConfig {
        match self.tela {
            TelaConfig::SobreDispositivo => {
                let y_rod = (h.saturating_sub(132)) as i32;
                if y >= y_rod {
                    self.tela = TelaConfig::Menu;
                    return ResultadoConfig::RedesenharGc16;
                }
                ResultadoConfig::Continuar
            }
            TelaConfig::DestaquesNotas => {
                let y_rod = (h.saturating_sub(132)) as i32;
                if y >= y_rod {
                    let col = ((x.clamp(0, w as i32 - 1) * 3) / (w as i32).max(1)).clamp(0, 2);
                    let total_pags = self.notas.len().div_ceil(7).max(1);
                    match col {
                        0 if self.pag_notas > 0 => {
                            self.pag_notas -= 1;
                            return ResultadoConfig::RedesenharDu;
                        }
                        1 if self.pag_notas + 1 < total_pags => {
                            self.pag_notas += 1;
                            return ResultadoConfig::RedesenharDu;
                        }
                        2 => {
                            self.tela = TelaConfig::Menu;
                            return ResultadoConfig::RedesenharGc16;
                        }
                        _ => {}
                    }
                }
                ResultadoConfig::Continuar
            }
            TelaConfig::ConfirmarReinicio => {
                let y_rod = (h.saturating_sub(148)) as i32;
                if y >= y_rod {
                    if x < (w as i32) / 2 {
                        self.tela = TelaConfig::Menu;
                        return ResultadoConfig::RedesenharGc16;
                    }
                    if !modo_simulacao {
                        let _ = Command::new("/sbin/reboot").status();
                    }
                    self.tela = TelaConfig::Menu;
                    self.status_msg = "Reiniciando Kindle...".to_string();
                    return ResultadoConfig::RedesenharDu;
                }
                ResultadoConfig::Continuar
            }
            TelaConfig::Menu => {
                let y_rod = (h.saturating_sub(140)) as i32;
                if y >= y_rod {
                    let col = ((x.clamp(0, w as i32 - 1) * 3) / (w as i32).max(1)).clamp(0, 2);
                    return match col {
                        0 => {
                            if self.pag_menu != 0 {
                                self.pag_menu = 0;
                                ResultadoConfig::RedesenharDu
                            } else {
                                ResultadoConfig::Continuar
                            }
                        }
                        1 => {
                            if self.pag_menu != 1 {
                                self.pag_menu = 1;
                                ResultadoConfig::RedesenharDu
                            } else {
                                ResultadoConfig::Continuar
                            }
                        }
                        _ => ResultadoConfig::VoltarBiblioteca,
                    };
                }
                if y >= 128 && y < y_rod {
                    let slot = ((y - 128) / 164) as usize;
                    if slot >= 7 {
                        return ResultadoConfig::Continuar;
                    }
                    let idx_global = self.pag_menu * 7 + slot;
                    return match idx_global {
                        0 => {
                            self.alternar_modo_escuro(modo_simulacao);
                            ResultadoConfig::AlternarModoEscuro
                        }
                        1 => ResultadoConfig::AlternarEconomiaExtrema,
                        2 => ResultadoConfig::CiclarVisualizacao,
                        3 => ResultadoConfig::CiclarOrdenacao,
                        4 => ResultadoConfig::CiclarTempoTela,
                        5 => {
                            if !modo_simulacao {
                                alternar_controle_remoto();
                                std::thread::sleep(std::time::Duration::from_millis(350));
                            }
                            self.status_msg = if controle_remoto_ativo() {
                                "Controle a Distancia LIGADO.".to_string()
                            } else {
                                "Controle a Distancia DESLIGADO (0% CPU).".to_string()
                            };
                            ResultadoConfig::RedesenharGc16
                        }
                        6 => ResultadoConfig::ReindexarBiblioteca,
                        7 => ResultadoConfig::IniciarAlteracaoSenha,
                        8 => {
                            self.notas = crate::biblioteca_ext::carregar_destaques_clippings(dir_livros);
                            self.pag_notas = 0;
                            self.tela = TelaConfig::DestaquesNotas;
                            ResultadoConfig::RedesenharGc16
                        }
                        9 => {
                            self.tela = TelaConfig::SobreDispositivo;
                            ResultadoConfig::RedesenharGc16
                        }
                        10 => {
                            self.status_msg = "Suspendendo tela...".to_string();
                            ResultadoConfig::SuspenderAgora
                        }
                        11 => {
                            self.tela = TelaConfig::ConfirmarReinicio;
                            ResultadoConfig::RedesenharGc16
                        }
                        12 => ResultadoConfig::VoltarAmazon,
                        _ => ResultadoConfig::Continuar,
                    };
                }
                ResultadoConfig::Continuar
            }
        }
    }
}

/// Atualiza `auto_suspend_timeout_seconds` também no KOReader para manter ambos sincronizados.
pub fn sincronizar_timeout_koreader(min: u32) {
    let segs = min.saturating_mul(60);
    if let Ok(txt) = fs::read_to_string(LUA_KOREADER) {
        let mut novo = String::with_capacity(txt.len() + 32);
        let mut encontrou = false;
        for linha in txt.lines() {
            if linha.contains("auto_suspend_timeout_seconds") {
                novo.push_str(&format!("    [\"auto_suspend_timeout_seconds\"] = {segs},\n"));
                encontrou = true;
            } else {
                novo.push_str(linha);
                novo.push('\n');
            }
        }
        if encontrou {
            let tmp = format!("{LUA_KOREADER}.tmp");
            if fs::write(&tmp, novo).is_ok() {
                let _ = fs::rename(&tmp, LUA_KOREADER);
            }
        }
    }
}

pub fn controle_remoto_ativo() -> bool {
    if let Ok(txt) = fs::read_to_string("/var/run/kindle-remoted.pid") {
        if let Ok(pid) = txt.trim().parse::<u32>() {
            return PathBuf::from(format!("/proc/{pid}")).exists();
        }
    }
    false
}

pub fn alternar_controle_remoto() {
    let bin = "/var/local/kindle-controle/bin/kindle-remoted";
    if controle_remoto_ativo() {
        let _ = Command::new(bin)
            .arg("parar")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    } else {
        let _ = Command::new("/usr/bin/lipc-set-prop")
            .args(["com.lab126.cmd", "wirelessEnable", "1"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = Command::new(bin)
            .arg("iniciar")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

pub fn obter_ip_wlan0() -> Option<String> {
    let out = Command::new("/sbin/ifconfig").arg("wlan0").output().ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    for linha in txt.lines() {
        if let Some(pos) = linha.find("inet addr:") {
            let resto = &linha[pos + 10..];
            let ip = resto.split_whitespace().next()?;
            if !ip.is_empty() {
                return Some(ip.to_string());
            }
        }
    }
    None
}

fn coletar_info_dispositivo() -> Vec<String> {
    let bat = Path::new("/sys/class/power_supply/bd71827_bat");
    let cap = fs::read_to_string(bat.join("capacity")).unwrap_or_else(|_| "?".into());
    let volt = fs::read_to_string(bat.join("voltage_now"))
        .ok()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .map(|v| format!("{:.0} mV", v / 1000.0))
        .unwrap_or_else(|| "?".into());
    let cfull = fs::read_to_string(bat.join("charge_full"))
        .ok()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .unwrap_or(0.0);
    let cdes = fs::read_to_string(bat.join("charge_full_design"))
        .ok()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .unwrap_or(1500000.0);
    let saude = if cdes > 0.0 && cfull > 0.0 {
        format!("{:.1}% ({:.0}/{:.0} mAh)", (cfull / cdes) * 100.0, cfull / 1000.0, cdes / 1000.0)
    } else {
        "N/D".into()
    };
    let temp = fs::read_to_string(bat.join("temp"))
        .ok()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .map(|t| format!("{:.1} C", t / 10.0))
        .unwrap_or_else(|| "?".into());

    let mem = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut mem_avail_mb = 0.0;
    let mut mem_tot_mb = 0.0;
    for l in mem.lines() {
        if let Some(v) = l.strip_prefix("MemAvailable:") {
            mem_avail_mb = v.split_whitespace().next().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0) / 1024.0;
        } else if let Some(v) = l.strip_prefix("MemTotal:") {
            mem_tot_mb = v.split_whitespace().next().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0) / 1024.0;
        }
    }

    let ip = obter_ip_wlan0().unwrap_or_else(|| "Desconectado".into());
    let remoto = if controle_remoto_ativo() { "LIGADO (porta 19443)" } else { "DESLIGADO (0% CPU)" };

    vec![
        "Modelo     : Kindle Paperwhite 4 (PQ94WIF / i.MX6SLL)".to_string(),
        "Interface  : Kindle Rust OS (ARMv7 Cortex-A9 + NEON)".to_string(),
        format!("Bateria    : {}%  |  {}  |  Temp: {}", cap.trim(), volt, temp),
        format!("Saude LiPo : {saude}"),
        format!("RAM Livre  : {:.1} MB / {:.1} MB", mem_avail_mb, mem_tot_mb),
        format!("IP Wi-Fi   : {ip}"),
        format!("Remoto KRPC: {remoto}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_config_alterna_modo_escuro_e_abre_sobre() {
        let mut cfg = EstadoConfigUi {
            tela: TelaConfig::Menu,
            modo_escuro: false,
            status_msg: String::new(),
            notas: Vec::new(),
            pag_notas: 0,
            pag_menu: 0,
        };
        let dir = Path::new(".");
        // Cartão 1 (slot 0 -> y=180): Modo Escuro exclusivo
        assert_eq!(
            cfg.processar_toque(500, 180, 1072, 1448, dir, true),
            ResultadoConfig::AlternarModoEscuro
        );
        assert!(cfg.modo_escuro);
        // Cartão 2 (slot 1 -> y=340): Perfil de Desempenho exclusivo
        assert_eq!(
            cfg.processar_toque(500, 340, 1072, 1448, dir, true),
            ResultadoConfig::AlternarEconomiaExtrema
        );
        // Vai para Página 2 (botão do meio no rodapé)
        assert_eq!(
            cfg.processar_toque(500, 1380, 1072, 1448, dir, true),
            ResultadoConfig::RedesenharDu
        );
        assert_eq!(cfg.pag_menu, 1);
        // Cartão 10 (slot 2 na página 2 -> y=128+2*164+40 = 496): Sobre o Dispositivo
        assert_eq!(
            cfg.processar_toque(500, 496, 1072, 1448, dir, true),
            ResultadoConfig::RedesenharGc16
        );
        assert_eq!(cfg.tela, TelaConfig::SobreDispositivo);
        // Voltar rodape
        assert_eq!(
            cfg.processar_toque(500, 1380, 1072, 1448, dir, true),
            ResultadoConfig::RedesenharGc16
        );
        assert_eq!(cfg.tela, TelaConfig::Menu);
    }
}
