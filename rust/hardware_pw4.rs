//! Camada de abstração de hardware e energia para o Kindle Paperwhite 4 (`rex` / `i.MX6SLL`).
//!
//! Isola todo acesso direto a `sysfs`, `/proc/touch`, `/sys/power/state`, `cpufreq`, `iwconfig`,
//! `lipc` e inicialização do KOReader — mantendo `shell_fb.rs` focado exclusivamente em UI.

use crate::biblioteca_ext::PerfilDesempenho;
use crate::capas_kcov::desenhar_tela_repouso_no_buffer;
use crate::epdc_fb::DispositivoEpdcFb;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub const CAMINHO_BACKLIGHT: &str = "/sys/class/backlight/bl/brightness";
pub const CAMINHO_BACKLIGHT_MAX: &str = "/sys/class/backlight/bl/max_brightness";
pub const CAMINHO_BATERIA_CAP: &str = "/sys/class/power_supply/bd71827_bat/capacity";
pub const DIR_CAPAS_PADRAO: &str = "/mnt/us/ferramentas_otimizacao/capas";
pub const ARQ_TIMEOUT_TELA: &str = "/var/local/kindle-controle/tela_timeout_min.txt";

/// Opções de tempo de inércia da tela (em minutos). Padrão obrigatório: 10 minutos.
pub const OPCOES_TIMEOUT_MIN: [u32; 5] = [5, 10, 15, 30, 60];
pub const TIMEOUT_TELA_PADRAO_MIN: u32 = 10;

pub fn carregar_timeout_tela_min() -> u32 {
    fs::read_to_string(ARQ_TIMEOUT_TELA)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|m| OPCOES_TIMEOUT_MIN.contains(m))
        .unwrap_or(TIMEOUT_TELA_PADRAO_MIN)
}

pub fn salvar_timeout_tela_min(min: u32) {
    if let Some(dir) = Path::new(ARQ_TIMEOUT_TELA).parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(ARQ_TIMEOUT_TELA, format!("{min}\n"));
}

pub fn aplicar_timeout_tela_powerd(min: u32) {
    let segs = min.saturating_mul(60).to_string();
    let _ = Command::new("/usr/bin/lipc-set-prop")
        .args(["com.lab126.powerd", "screenSaverTimeout", &segs])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

pub fn ler_bateria_pct() -> u32 {
    fs::read_to_string(CAMINHO_BATERIA_CAP)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(100)
}

pub fn ler_brilho_atual() -> (i32, i32) {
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

pub fn definir_brilho_absoluto(valor: i32) {
    let (_, max) = ler_brilho_atual();
    let novo = valor.clamp(0, max);
    if let Ok(mut f) = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(CAMINHO_BACKLIGHT)
    {
        let _ = write!(f, "{novo}\n");
    }
}

pub fn ajustar_brilho(delta: i32) {
    let (cur, max) = ler_brilho_atual();
    definir_brilho_absoluto((cur + delta).clamp(0, max));
}

/// Verifica estado do rádio Wi-Fi diretamente via `sysfs` (0 `fork/exec`, < 0,05 ms).
pub fn ler_wifi_ativo() -> bool {
    if let Ok(st) = fs::read_to_string("/sys/class/net/wlan0/operstate") {
        let s = st.trim();
        if s == "up" || s == "dormant" {
            return true;
        }
        if s == "down" {
            return false;
        }
    }
    Path::new("/sys/class/net/wlan0").exists()
        && fs::read_to_string("/sys/class/net/wlan0/flags")
            .ok()
            .and_then(|f| u32::from_str_radix(f.trim().trim_start_matches("0x"), 16).ok())
            .map(|flags| (flags & 0x1) != 0)
            .unwrap_or(false)
}

/// Leitura direta em 1 único sysfs no PW4 (`/sys/devices/soc0/rex_hall/hall_detect`).
pub fn capa_magnetica_fechada() -> bool {
    if let Ok(v) = fs::read_to_string("/sys/devices/soc0/rex_hall/hall_detect") {
        return v.trim() == "1";
    }
    if let Ok(v) = fs::read_to_string("/sys/devices/soc0/rex_hall/hall_hw_state") {
        return v.trim() == "1";
    }
    false
}

/// Garante que o driver `goodix-ts` (`/proc/touch`) está fisicamente ligado e destravado
/// (`GTP power on` -> `Guitar reset` -> `GTP wakeup sleep` -> `Esd started`).
pub fn garantir_touch_destravado() {
    let _ = fs::write("/proc/touch", b"unlock\n");
}

/// Aplica no kernel Linux o perfil de desempenho escolhido pelo usuário em Configurações:
/// - `UltraEconomico`: `powersave` 396 MHz fixo (menor Vcore) + Wi-Fi 10 dBm / power-save;
/// - `Balanceado`: `ondemand` calibrado (396 <-> 996 MHz, `up_threshold=55`, `40 ms`) + Wi-Fi 12 dBm;
/// - `Ultrarrapido`: `performance` 996 MHz fixo (máxima capacidade de processamento).
pub fn aplicar_perfil_desempenho(perfil: PerfilDesempenho) {
    match perfil {
        PerfilDesempenho::UltraEconomico => {
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor", b"powersave\n");
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_min_freq", b"396000\n");
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq", b"396000\n");
            if ler_wifi_ativo() {
                let _ = Command::new("/usr/sbin/iwconfig")
                    .args(["wlan0", "power", "on"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                let _ = Command::new("/usr/sbin/iwconfig")
                    .args(["wlan0", "txpower", "10"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
        PerfilDesempenho::Balanceado => {
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor", b"ondemand\n");
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_min_freq", b"396000\n");
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq", b"996000\n");
            let _ = fs::write("/sys/devices/system/cpu/cpufreq/ondemand/up_threshold", b"55\n");
            let _ = fs::write("/sys/devices/system/cpu/cpufreq/ondemand/sampling_rate", b"40000\n");
            let _ = fs::write("/sys/devices/system/cpu/cpufreq/ondemand/sampling_down_factor", b"1\n");
            let _ = fs::write("/sys/devices/system/cpu/cpufreq/ondemand/ignore_nice_load", b"1\n");
            if ler_wifi_ativo() {
                let _ = Command::new("/usr/sbin/iwconfig")
                    .args(["wlan0", "power", "on"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                let _ = Command::new("/usr/sbin/iwconfig")
                    .args(["wlan0", "txpower", "12"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
        PerfilDesempenho::Ultrarrapido => {
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor", b"performance\n");
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_min_freq", b"996000\n");
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq", b"996000\n");
        }
    }
}

/// Perfil usado durante a leitura no KOReader conforme o perfil escolhido pelo usuário.
pub fn aplicar_perfil_energia_leitura(perfil: PerfilDesempenho) {
    match perfil {
        PerfilDesempenho::UltraEconomico => {
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor", b"ondemand\n");
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_min_freq", b"396000\n");
            let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq", b"996000\n");
            let _ = fs::write("/sys/devices/system/cpu/cpufreq/ondemand/up_threshold", b"85\n");
        }
        PerfilDesempenho::Balanceado => aplicar_perfil_desempenho(PerfilDesempenho::Balanceado),
        PerfilDesempenho::Ultrarrapido => aplicar_perfil_desempenho(PerfilDesempenho::Ultrarrapido),
    }
}

/// Suspensão profunda nativa validada no silício do Kindle Paperwhite 4 (`rex`).
pub fn entrar_repouso_nativo_pw4(
    fb: &mut DispositivoEpdcFb,
    tela_repouso: &mut [u8],
    w: usize,
    h: usize,
    capa_kcov: Option<&[u8]>,
    perfil_usuario: PerfilDesempenho,
) {
    let (brilho_ant, _) = ler_brilho_atual();
    definir_brilho_absoluto(0);
    let _ = fs::write("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor", b"powersave\n");

    desenhar_tela_repouso_no_buffer(fb, tela_repouso, w, h, capa_kcov);

    let _ = fs::write("/proc/touch", b"lock\n");
    std::thread::sleep(std::time::Duration::from_millis(80));

    let mut tentativas_ebusy = 0u32;
    loop {
        let dormiu = match OpenOptions::new().write(true).open("/sys/power/state") {
            Ok(mut f) => f.write_all(b"mem\n").is_ok(),
            Err(_) => false,
        };
        if !dormiu {
            if capa_magnetica_fechada() {
                std::thread::sleep(std::time::Duration::from_millis(1000));
                continue;
            }
            tentativas_ebusy += 1;
            if tentativas_ebusy >= 15 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
            continue;
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
        if capa_magnetica_fechada() {
            tentativas_ebusy = 0;
            continue;
        }
        break;
    }

    let _ = fs::write("/proc/touch", b"unlock\n");
    std::thread::sleep(std::time::Duration::from_millis(340));
    aplicar_perfil_desempenho(perfil_usuario);

    if brilho_ant > 0 {
        definir_brilho_absoluto(brilho_ant);
    }
}

/// Lê a hora local `HH:MM` diretamente via `localtime_r` (ajustando UTC -> BRT `UTC-3`).
pub fn ler_hora_atual_hhmm() -> String {
    #[cfg(target_os = "linux")]
    #[allow(deprecated)]
    unsafe {
        let mut t: libc::time_t = 0;
        libc::time(&mut t);
        let mut tm: libc::tm = std::mem::zeroed();
        if !libc::localtime_r(&t, &mut tm).is_null() {
            let hora = if tm.tm_gmtoff == 0 {
                (tm.tm_hour + 24 - 3) % 24
            } else {
                tm.tm_hour
            };
            return format!("{:02}:{:02}", hora, tm.tm_min);
        }
    }
    "--:--".to_string()
}

/// Abre o livro no motor C/C++ do KOReader evitando o pop-up `update_once.marker` e
/// aplicando o perfil de energia de leitura configurado pelo usuário.
pub fn abrir_livro_koreader(caminho: &Path, perfil: PerfilDesempenho) {
    let ko_dir = Path::new("/mnt/us/koreader");
    if ko_dir.join("reader.lua").exists() {
        aplicar_perfil_energia_leitura(perfil);
        let _ = fs::remove_file(ko_dir.join("update_once.marker"));
        let _ = fs::copy(ko_dir.join("koreader.sh"), "/var/tmp/koreader.sh");
        let _ = Command::new("./reader.lua")
            .arg(caminho)
            .current_dir(ko_dir)
            .env("KOREADER_DIR", "/mnt/us/koreader")
            .env("LC_ALL", "en_US.UTF-8")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        aplicar_perfil_desempenho(perfil);
    }
}
