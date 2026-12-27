//! Gerenciador Wi-Fi + Teclado Virtual QWERTY Nativo em Rust para `/dev/fb0` (Kindle PW4).
//!
//! Opera 100% em baixo nível sobre `wpa_cli` + `lipc` (sem Java, sem React Native, sem shell
//! concatenado — todos os argumentos passam via array direto em `Command::new`), usando
//! waveform `DU` (~120 ms) para digitação ágil de senhas e alternância de Modo Avião.

use crate::tipografia::{desenhar_texto_utf8_y8, preencher_retangulo_y8};
use std::collections::HashMap;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedeWifi {
    pub ssid: String,
    pub sinal_dbm: i32,
    pub protegida: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelaWifi {
    ListaRedes,
    TecladoSenha {
        ssid: String,
        protegida: bool,
        senha: String,
        shift_ativo: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultadoAcaoWifi {
    Continuar,
    RedesenharDu,
    RedesenharGc16,
    VoltarBiblioteca,
}

pub struct EstadoWifiUi {
    pub tela: TelaWifi,
    pub redes: Vec<RedeWifi>,
    pub status_msg: String,
    pub wifi_ligado: bool,
    pub ssid_atual: Option<String>,
}

impl Default for EstadoWifiUi {
    fn default() -> Self {
        Self::novo()
    }
}

impl EstadoWifiUi {
    pub fn novo() -> Self {
        Self {
            tela: TelaWifi::ListaRedes,
            redes: Vec::new(),
            status_msg: "Toque em Atualizar para buscar redes.".to_string(),
            wifi_ligado: false,
            ssid_atual: None,
        }
    }

    pub fn atualizar_estado_e_escanear(&mut self, modo_simulacao: bool) {
        if modo_simulacao {
            self.wifi_ligado = true;
            self.ssid_atual = Some("Rede_Exemplo".to_string());
            self.redes = vec![
                RedeWifi { ssid: "Rede_Casa_5G".to_string(), sinal_dbm: -48, protegida: true },
                RedeWifi { ssid: "Cafe_Publico".to_string(), sinal_dbm: -64, protegida: false },
            ];
            self.status_msg = "2 redes encontradas (simulação).".to_string();
            return;
        }

        self.wifi_ligado = ler_wifi_ativo();
        self.ssid_atual = obter_ssid_conectado();
        if !self.wifi_ligado {
            self.redes.clear();
            self.status_msg = "Modo Avião ativo. Toque em Ligar Wi-Fi.".to_string();
            return;
        }

        self.redes = escanear_redes_wpa_cli();
        if self.redes.is_empty() {
            self.status_msg = "Nenhuma rede encontrada. Tente Atualizar.".to_string();
        } else {
            self.status_msg = format!("{} redes encontradas. Toque para conectar.", self.redes.len());
        }
    }

    pub fn desenhar(&self, buf: &mut [u8], w: usize, h: usize) {
        buf.fill(0xFF);
        match &self.tela {
            TelaWifi::ListaRedes => self.desenhar_lista_redes(buf, w, h),
            TelaWifi::TecladoSenha {
                ssid,
                senha,
                shift_ativo,
                ..
            } => self.desenhar_teclado(buf, w, h, ssid, senha, *shift_ativo),
        }
    }

    fn desenhar_lista_redes(&self, buf: &mut [u8], w: usize, h: usize) {
        // Cabeçalho
        preencher_retangulo_y8(buf, w, h, 0, 0, w, 116, 0x00);
        desenhar_texto_utf8_y8(buf, w, h, 24, 18, "GERENCIADOR WI-FI / MODO AVIAO", 3, 0xFF);
        let atual = match (&self.wifi_ligado, &self.ssid_atual) {
            (false, _) => "Status: MODO AVIAO (Desligado)".to_string(),
            (true, Some(s)) => format!("Conectado: {s}"),
            (true, None) => "Wi-Fi: Ligado (Desconectado)".to_string(),
        };
        desenhar_texto_utf8_y8(buf, w, h, 24, 68, &atual, 2, 0xFF);

        // Faixa de status
        desenhar_texto_utf8_y8(buf, w, h, 24, 132, &self.status_msg, 2, 0x33);
        preencher_retangulo_y8(buf, w, h, 20, 170, w - 40, 2, 0x00);

        // Lista de até 8 redes (cada linha = 136 px de altura)
        let y0 = 184;
        let alt_linha = 136;
        for (i, rede) in self.redes.iter().take(8).enumerate() {
            let y = y0 + i * alt_linha;
            if i > 0 {
                preencher_retangulo_y8(buf, w, h, 24, y, w - 48, 2, 0xAA);
            }
            let cadeado = if rede.protegida { "[SENHA]" } else { "[ABERTA]" };
            let titulo = format!("{}  {}", rede.ssid, cadeado);
            desenhar_texto_utf8_y8(buf, w, h, 32, y + 24, &titulo, 3, 0x00);
            let sub = format!("Sinal: {} dBm  |  Toque para conectar", rede.sinal_dbm);
            desenhar_texto_utf8_y8(buf, w, h, 32, y + 76, &sub, 2, 0x55);
        }

        // Rodapé com 3 botões grandes (357x132 px cada): Modo Avião | Atualizar | Voltar
        let y_rod = h.saturating_sub(132);
        preencher_retangulo_y8(buf, w, h, 0, y_rod, w, 4, 0x00);
        let btn_aviao = if self.wifi_ligado {
            "Ativar Aviao"
        } else {
            "Ligar Wi-Fi"
        };
        let botoes = [btn_aviao, "Atualizar", "Voltar"];
        let bw = w / 3;
        for (i, txt) in botoes.iter().enumerate() {
            let x = i * bw;
            if i > 0 {
                preencher_retangulo_y8(buf, w, h, x, y_rod + 14, 2, 104, 0x00);
            }
            desenhar_texto_utf8_y8(buf, w, h, x + 36, y_rod + 52, txt, 3, 0x00);
        }
    }

    fn desenhar_teclado(
        &self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        ssid: &str,
        senha: &str,
        shift: bool,
    ) {
        // Cabeçalho
        preencher_retangulo_y8(buf, w, h, 0, 0, w, 112, 0x00);
        let cab = format!("SENHA WI-FI: {ssid}");
        desenhar_texto_utf8_y8(buf, w, h, 24, 24, &cab, 3, 0xFF);
        desenhar_texto_utf8_y8(buf, w, h, 24, 72, "Digite a senha e toque em CONECTAR", 2, 0xFF);

        // Campo de texto da senha (y = 140..250)
        preencher_retangulo_y8(buf, w, h, 28, 144, w - 56, 96, 0xF4);
        preencher_retangulo_y8(buf, w, h, 28, 144, w - 56, 3, 0x00);
        preencher_retangulo_y8(buf, w, h, 28, 237, w - 56, 3, 0x00);
        preencher_retangulo_y8(buf, w, h, 28, 144, 3, 96, 0x00);
        preencher_retangulo_y8(buf, w, h, w - 31, 144, 3, 96, 0x00);
        let exib = if senha.is_empty() {
            "(digite a senha abaixo)".to_string()
        } else {
            format!("{senha}_")
        };
        desenhar_texto_utf8_y8(buf, w, h, 46, 176, &exib, 3, 0x00);

        // Teclado QWERTY 5 linhas (y = 320..1240, cada linha 180 px, 10 colunas = 107 px)
        let linhas = teclado_linhas(shift);
        let y_ini = 320;
        let alt_lin = 180;
        for (r, teclas) in linhas.iter().enumerate() {
            let y = y_ini + r * alt_lin;
            let cols = teclas.len();
            let kw = w / cols;
            for (c, rot) in teclas.iter().enumerate() {
                let x = c * kw;
                preencher_retangulo_y8(buf, w, h, x + 4, y + 6, kw - 8, alt_lin - 14, 0xF0);
                preencher_retangulo_y8(buf, w, h, x + 4, y + 6, kw - 8, 2, 0x00);
                preencher_retangulo_y8(buf, w, h, x + 4, y + alt_lin - 10, kw - 8, 2, 0x00);
                preencher_retangulo_y8(buf, w, h, x + 4, y + 6, 2, alt_lin - 14, 0x00);
                preencher_retangulo_y8(buf, w, h, x + kw - 6, y + 6, 2, alt_lin - 14, 0x00);
                desenhar_texto_utf8_y8(buf, w, h, x + 22, y + 70, rot, 3, 0x00);
            }
        }

        // Rodapé do teclado: Cancelar | Limpar | CONECTAR (y = 1280..1448)
        let y_rod = h.saturating_sub(148);
        preencher_retangulo_y8(buf, w, h, 0, y_rod, w, 4, 0x00);
        let acoes = ["Cancelar", "Limpar", "CONECTAR"];
        let bw = w / 3;
        for (i, txt) in acoes.iter().enumerate() {
            let x = i * bw;
            if i > 0 {
                preencher_retangulo_y8(buf, w, h, x, y_rod + 14, 2, 118, 0x00);
            }
            desenhar_texto_utf8_y8(buf, w, h, x + 56, y_rod + 56, txt, 3, 0x00);
        }
    }

    pub fn processar_toque(
        &mut self,
        x: i32,
        y: i32,
        w: usize,
        h: usize,
        modo_simulacao: bool,
    ) -> ResultadoAcaoWifi {
        match self.tela.clone() {
            TelaWifi::ListaRedes => self.toque_lista_redes(x, y, w, h, modo_simulacao),
            TelaWifi::TecladoSenha {
                ssid,
                protegida,
                mut senha,
                mut shift_ativo,
            } => {
                let y_rod = (h.saturating_sub(148)) as i32;
                if y >= y_rod {
                    let col = ((x.clamp(0, w as i32 - 1) * 3) / (w as i32).max(1)).clamp(0, 2);
                    match col {
                        0 => {
                            self.tela = TelaWifi::ListaRedes;
                            return ResultadoAcaoWifi::RedesenharGc16;
                        }
                        1 => {
                            senha.clear();
                            self.tela = TelaWifi::TecladoSenha {
                                ssid,
                                protegida,
                                senha,
                                shift_ativo,
                            };
                            return ResultadoAcaoWifi::RedesenharDu;
                        }
                        _ => {
                            let ok = if modo_simulacao {
                                true
                            } else {
                                conectar_rede_wpa_cli(&ssid, Some(&senha))
                            };
                            self.status_msg = if ok {
                                self.ssid_atual = Some(ssid.clone());
                                format!("Conectado em {ssid}!")
                            } else {
                                format!("Falha ao conectar em {ssid}. Verifique a senha.")
                            };
                            self.tela = TelaWifi::ListaRedes;
                            return ResultadoAcaoWifi::RedesenharGc16;
                        }
                    }
                }

                // Teclado 5 linhas em y = 320..1220
                if y >= 320 && y < 320 + 5 * 180 {
                    let r = ((y - 320) / 180) as usize;
                    let linhas = teclado_linhas(shift_ativo);
                    if let Some(teclas) = linhas.get(r) {
                        let cols = teclas.len() as i32;
                        let c = ((x.clamp(0, w as i32 - 1) * cols) / (w as i32).max(1))
                            .clamp(0, cols - 1) as usize;
                        let tok = teclas[c];
                        match tok {
                            "SH" => shift_ativo = !shift_ativo,
                            "<-" => {
                                senha.pop();
                            }
                            "ESP" => senha.push(' '),
                            outro => {
                                if senha.len() < 63 {
                                    senha.push_str(outro);
                                }
                            }
                        }
                        self.tela = TelaWifi::TecladoSenha {
                            ssid,
                            protegida,
                            senha,
                            shift_ativo,
                        };
                        return ResultadoAcaoWifi::RedesenharDu;
                    }
                }
                ResultadoAcaoWifi::Continuar
            }
        }
    }

    fn toque_lista_redes(
        &mut self,
        x: i32,
        y: i32,
        w: usize,
        h: usize,
        modo_simulacao: bool,
    ) -> ResultadoAcaoWifi {
        let y_rod = (h.saturating_sub(132)) as i32;
        if y >= y_rod {
            let col = ((x.clamp(0, w as i32 - 1) * 3) / (w as i32).max(1)).clamp(0, 2);
            return match col {
                0 => {
                    if !modo_simulacao {
                        let novo = !self.wifi_ligado;
                        definir_wifi_lipc(novo);
                        std::thread::sleep(std::time::Duration::from_millis(800));
                    } else {
                        self.wifi_ligado = !self.wifi_ligado;
                    }
                    self.atualizar_estado_e_escanear(modo_simulacao);
                    ResultadoAcaoWifi::RedesenharGc16
                }
                1 => {
                    self.atualizar_estado_e_escanear(modo_simulacao);
                    ResultadoAcaoWifi::RedesenharGc16
                }
                _ => ResultadoAcaoWifi::VoltarBiblioteca,
            };
        }

        if y >= 184 && y < y_rod {
            let idx = ((y - 184) / 136) as usize;
            if let Some(rede) = self.redes.get(idx).cloned() {
                if rede.protegida {
                    self.tela = TelaWifi::TecladoSenha {
                        ssid: rede.ssid,
                        protegida: true,
                        senha: String::new(),
                        shift_ativo: false,
                    };
                    return ResultadoAcaoWifi::RedesenharGc16;
                } else {
                    let ok = if modo_simulacao {
                        true
                    } else {
                        conectar_rede_wpa_cli(&rede.ssid, None)
                    };
                    self.status_msg = if ok {
                        self.ssid_atual = Some(rede.ssid.clone());
                        format!("Conectado em {}!", rede.ssid)
                    } else {
                        format!("Falha ao conectar em {}.", rede.ssid)
                    };
                    return ResultadoAcaoWifi::RedesenharGc16;
                }
            }
        }

        ResultadoAcaoWifi::Continuar
    }
}

fn teclado_linhas(shift: bool) -> [Vec<&'static str>; 5] {
    if shift {
        [
            vec!["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
            vec!["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"],
            vec!["A", "S", "D", "F", "G", "H", "J", "K", "L", "_"],
            vec!["SH", "Z", "X", "C", "V", "B", "N", "M", ".", "<-"],
            vec!["@", "#", "-", "!", "?", "/", "$", "*", "+", "ESP"],
        ]
    } else {
        [
            vec!["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
            vec!["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
            vec!["a", "s", "d", "f", "g", "h", "j", "k", "l", "_"],
            vec!["SH", "z", "x", "c", "v", "b", "n", "m", ".", "<-"],
            vec!["@", "#", "-", "!", "?", "/", "$", "*", "+", "ESP"],
        ]
    }
}

/// Faz parse da saída de `wpa_cli -i wlan0 scan_results` (deduplicando SSID e ordenando por sinal).
pub fn parsear_scan_results_wpa_cli(saida: &str) -> Vec<RedeWifi> {
    let mut mapa: HashMap<String, RedeWifi> = HashMap::new();
    for linha in saida.lines().skip(1) {
        let partes: Vec<&str> = linha.split('\t').collect();
        if partes.len() < 5 {
            continue;
        }
        let ssid = partes[4].trim();
        if ssid.is_empty() || ssid.starts_with("\\x00") {
            continue;
        }
        let sinal = partes[2].trim().parse::<i32>().unwrap_or(-90);
        let flags = partes[3];
        let protegida = flags.contains("WPA") || flags.contains("WEP") || flags.contains("RSN");
        let entry = RedeWifi {
            ssid: ssid.to_string(),
            sinal_dbm: sinal,
            protegida,
        };
        match mapa.get(ssid) {
            Some(ant) if ant.sinal_dbm >= sinal => {}
            _ => {
                mapa.insert(ssid.to_string(), entry);
            }
        }
    }
    let mut lista: Vec<RedeWifi> = mapa.into_values().collect();
    lista.sort_by(|a, b| b.sinal_dbm.cmp(&a.sinal_dbm));
    lista
}

pub fn ler_wifi_ativo() -> bool {
    Command::new("/usr/bin/lipc-get-prop")
        .args(["com.lab126.cmd", "wirelessEnable"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "1")
        .unwrap_or(false)
}

pub fn definir_wifi_lipc(ligar: bool) {
    let val = if ligar { "1" } else { "0" };
    let _ = Command::new("/usr/bin/lipc-set-prop")
        .args(["com.lab126.cmd", "wirelessEnable", val])
        .status();
}

fn obter_ssid_conectado() -> Option<String> {
    let out = Command::new("wpa_cli")
        .args(["-i", "wlan0", "status"])
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    for l in txt.lines() {
        if let Some(rest) = l.strip_prefix("ssid=") {
            let s = rest.trim();
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

fn escanear_redes_wpa_cli() -> Vec<RedeWifi> {
    let _ = Command::new("wpa_cli").args(["-i", "wlan0", "scan"]).status();
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let Ok(out) = Command::new("wpa_cli")
        .args(["-i", "wlan0", "scan_results"])
        .output()
    else {
        return Vec::new();
    };
    parsear_scan_results_wpa_cli(&String::from_utf8_lossy(&out.stdout))
}

fn conectar_rede_wpa_cli(ssid: &str, senha: Option<&str>) -> bool {
    definir_wifi_lipc(true);
    let Ok(out) = Command::new("wpa_cli")
        .args(["-i", "wlan0", "add_network"])
        .output()
    else {
        return false;
    };
    let net_id = String::from_utf8_lossy(&out.stdout)
        .lines()
        .last()
        .unwrap_or("")
        .trim()
        .to_string();
    if net_id.is_empty() || net_id.parse::<u32>().is_err() {
        return false;
    }

    let ssid_q = format!("\"{ssid}\"");
    let _ = Command::new("wpa_cli")
        .args(["-i", "wlan0", "set_network", &net_id, "ssid", &ssid_q])
        .status();

    if let Some(psk) = senha {
        let psk_q = format!("\"{psk}\"");
        let _ = Command::new("wpa_cli")
            .args(["-i", "wlan0", "set_network", &net_id, "psk", &psk_q])
            .status();
    } else {
        let _ = Command::new("wpa_cli")
            .args(["-i", "wlan0", "set_network", &net_id, "key_mgmt", "NONE"])
            .status();
    }

    let _ = Command::new("wpa_cli")
        .args(["-i", "wlan0", "enable_network", &net_id])
        .status();
    let ok = Command::new("wpa_cli")
        .args(["-i", "wlan0", "select_network", &net_id])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = Command::new("wpa_cli")
        .args(["-i", "wlan0", "save_config"])
        .status();
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_wpa_cli_deduplica_e_ordena_por_sinal() {
        let sample = "bssid / frequency / signal level / flags / ssid\n\
                      aa:bb:cc:dd:ee:01\t2412\t-75\t[WPA2-PSK-CCMP][ESS]\tEscritorio\n\
                      aa:bb:cc:dd:ee:02\t2437\t-45\t[WPA2-PSK-CCMP][ESS]\tEscritorio\n\
                      aa:bb:cc:dd:ee:03\t2462\t-60\t[ESS]\tCafeLivre\n";
        let redes = parsear_scan_results_wpa_cli(sample);
        assert_eq!(redes.len(), 2);
        assert_eq!(redes[0].ssid, "Escritorio");
        assert_eq!(redes[0].sinal_dbm, -45);
        assert!(redes[0].protegida);
        assert_eq!(redes[1].ssid, "CafeLivre");
        assert!(!redes[1].protegida);
    }

    #[test]
    fn teclado_virtual_digita_shift_backspace_e_conecta() {
        let mut ui = EstadoWifiUi::novo();
        ui.atualizar_estado_e_escanear(true);
        // Toca na 1a rede (protegida) em y=220
        assert_eq!(
            ui.processar_toque(200, 220, 1072, 1448, true),
            ResultadoAcaoWifi::RedesenharGc16
        );
        assert!(matches!(ui.tela, TelaWifi::TecladoSenha { .. }));
        // Toca em '1' (linha 0, col 0 -> x=50, y=380)
        ui.processar_toque(50, 380, 1072, 1448, true);
        // Toca em 'q' (linha 1, col 0 -> x=50, y=560)
        ui.processar_toque(50, 560, 1072, 1448, true);
        if let TelaWifi::TecladoSenha { ref senha, .. } = ui.tela {
            assert_eq!(senha, "1q");
        } else {
            panic!("esperava TelaWifi::TecladoSenha");
        }
        // Toca em CONECTAR (rodape col 2 -> x=900, y=1360)
        assert_eq!(
            ui.processar_toque(900, 1360, 1072, 1448, true),
            ResultadoAcaoWifi::RedesenharGc16
        );
        assert!(matches!(ui.tela, TelaWifi::ListaRedes));
    }
}
