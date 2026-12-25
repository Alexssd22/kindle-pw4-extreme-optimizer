//! Supervisor nativo de boot em Rust para Kindle Paperwhite 4 (PQ94WIF / rex).
//! Substitui os scripts shell `boot_guard_pesado.sh` e `otimizacao_pesada.sh`,
//! eliminando dezenas de `fork()`/`exec()` de `/bin/sh`, `grep`, `awk` e `sed` no boot.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FLAG_BOOT_PENDENTE: &str = "/var/local/kindle-controle/boot_pendente.flag";
const LOG_SUPERVISOR: &str = "/var/local/kindle-controle/logs/supervisor.log";
const SENTINELAS_MODO_SEGURO: [&str; 4] = [
    "/mnt/us/MODO_SEGURO",
    "/mnt/us/MODO_SEGURO.txt",
    "/mnt/us/modo_seguro",
    "/mnt/us/modo_seguro.txt",
];

/// Lista consolidada de 26 serviços não-vitais (1ª + 2ª rodadas cirúrgicas).
/// Serviços vitais (`powerd`, `lipcd`, `dbus`, `framework`, `kppmainapp`, `pillow`,
/// `statusbar`, `x`, `volumd`, `wifid`) NUNCA entram nesta lista.
const SERVICOS_DEBLOAT: [&str; 26] = [
    // 1ª rodada: telemetria, métricas, Bluetooth, áudio, loja, OTA
    "fastmetrics",
    "minerva_service",
    "minervad",
    "perfd",
    "demd",
    "stackdumpd",
    "logmgr",
    "btfd",
    "playermgr",
    "playermgr_limit",
    "stored",
    "mesquite",
    "progressivedownloads",
    "tmd",
    "todo",
    "acedropboxd",
    "ace_messaging_service",
    "ace_eventmgr",
    "otaupd",
    "otav3",
    // 2ª rodada: jobs periódicos de fundo não-vitais
    "poll_daemons",
    "contentpackd",
    "juno-acs-helper",
    "dynconfig",
    "dpmd",
    "rcm",
];

const SERVICOS_DEBLOAT_EXTRA: [&str; 3] = ["archive", "iohwlogs", "printklogs"];

const SERVICOS_VITAIS: [&str; 4] = ["powerd", "lipcd", "dbus", "framework"];

fn registrar_log(msg: &str) {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Some(dir) = Path::new(LOG_SUPERVISOR).parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(LOG_SUPERVISOR)
    {
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

fn escrever_sysfs(caminho: &str, valor: &str) -> bool {
    match OpenOptions::new().write(true).truncate(true).open(caminho) {
        Ok(mut f) => f.write_all(valor.as_bytes()).is_ok(),
        Err(_) => false,
    }
}

pub fn modo_seguro_ativo() -> Option<&'static str> {
    for s in SENTINELAS_MODO_SEGURO {
        if Path::new(s).exists() {
            return Some(s);
        }
    }
    None
}

fn aplicar_parametros_kernel_direto() -> usize {
    let mut aplicados = 0usize;

    // 1. eMMC /dev/mmcblk1 -> deadline + fila enxuta sem iostats
    let ajustes_emmc = [
        ("/sys/block/mmcblk1/queue/scheduler", "deadline\n"),
        ("/sys/block/mmcblk1/queue/read_ahead_kb", "128\n"),
        ("/sys/block/mmcblk1/queue/nr_requests", "64\n"),
        ("/sys/block/mmcblk1/queue/iostats", "0\n"),
    ];
    for (p, v) in ajustes_emmc {
        if escrever_sysfs(p, v) {
            aplicados += 1;
        }
    }

    // 2. Memória Virtual (sysctl via /proc/sys direto)
    let ajustes_vm = [
        ("/proc/sys/vm/swappiness", "10\n"),
        ("/proc/sys/vm/vfs_cache_pressure", "50\n"),
        ("/proc/sys/vm/page-cluster", "0\n"),
        ("/proc/sys/vm/dirty_writeback_centisecs", "3000\n"),
        ("/proc/sys/vm/dirty_expire_centisecs", "6000\n"),
        ("/proc/sys/vm/min_free_kbytes", "6144\n"),
        ("/proc/sys/kernel/printk", "3 4 1 3\n"),
    ];
    for (p, v) in ajustes_vm {
        if escrever_sysfs(p, v) {
            aplicados += 1;
        }
    }

    // 3. CPUFreq: piso real autodetectado (396000 kHz no rex) + ondemand calibrado
    let min_hw = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "396000".to_string());
    if escrever_sysfs(
        "/sys/devices/system/cpu/cpu0/cpufreq/scaling_min_freq",
        &format!("{min_hw}\n"),
    ) {
        aplicados += 1;
    }

    let ajustes_ondemand = [
        ("/sys/devices/system/cpu/cpufreq/ondemand/up_threshold", "88\n"),
        ("/sys/devices/system/cpu/cpufreq/ondemand/sampling_rate", "40000\n"),
        ("/sys/devices/system/cpu/cpufreq/ondemand/io_is_busy", "0\n"),
    ];
    for (p, v) in ajustes_ondemand {
        if escrever_sysfs(p, v) {
            aplicados += 1;
        }
    }

    aplicados
}

#[cfg(target_os = "linux")]
fn remontar_var_local_noatime() -> bool {
    use std::ffi::CString;
    let alvo = CString::new("/var/local").unwrap();
    let opts = CString::new("barrier=1,data=ordered").unwrap();
    let flags = libc::MS_REMOUNT | libc::MS_NOATIME;
    let rc = unsafe {
        libc::mount(
            std::ptr::null(),
            alvo.as_ptr(),
            std::ptr::null(),
            flags,
            opts.as_ptr().cast(),
        )
    };
    rc == 0
}

#[cfg(not(target_os = "linux"))]
fn remontar_var_local_noatime() -> bool {
    false
}

fn pausar_servicos_bloat() -> usize {
    let mut parados = 0usize;
    for svc in SERVICOS_DEBLOAT.iter().chain(SERVICOS_DEBLOAT_EXTRA.iter()) {
        if let Ok(st) = Command::new("/sbin/stop")
            .arg(svc)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        {
            if st.success() {
                parados += 1;
            }
        }
    }
    parados
}

fn verificar_servicos_vitais() -> bool {
    for svc in SERVICOS_VITAIS {
        let ok = Command::new("/sbin/status")
            .arg(svc)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("running"))
            .unwrap_or(false);
        if !ok {
            registrar_log(&format!("ALERTA: servico vital '{svc}' nao esta em execucao!"));
            return false;
        }
    }
    true
}

fn garantir_daemon_input_boost() {
    let st = crate::energia_boost::status_daemon_boost();
    if st.ativo {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe)
            .arg("boost")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// Executa o ciclo completo do Supervisor Nativo de Boot:
/// 1) Checa sentinela USB `MODO_SEGURO` e Dead Man's Switch de boot anterior;
/// 2) Grava flag `boot_pendente.flag`;
/// 3) Aplica kernel/eMMC/VM/CPUFreq + remount `noatime` via syscalls diretas;
/// 4) Pausa servicos de bloat e sobe `kindle-optd boost`;
/// 5) Se `aguardar_guard_s > 0`, aguarda estabilidade e remove `boot_pendente.flag`.
pub fn executar_supervisor_boot(aguardar_guard_s: u64) -> Result<String, String> {
    if let Some(sentinela) = modo_seguro_ativo() {
        let msg = format!("Modo Seguro detectado ({sentinela}): otimizacoes ignoradas.");
        registrar_log(&msg);
        return Ok(msg);
    }

    if Path::new(FLAG_BOOT_PENDENTE).exists() {
        let _ = fs::remove_file(FLAG_BOOT_PENDENTE);
        let msg = "Dead Man's Switch acionado: boot anterior nao concluiu 60 s; iniciando em modo conservador.";
        registrar_log(msg);
        return Ok(msg.to_string());
    }

    if let Some(dir) = Path::new(FLAG_BOOT_PENDENTE).parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(FLAG_BOOT_PENDENTE, b"pendente\n");

    let n_kernel = aplicar_parametros_kernel_direto();
    let remount_ok = remontar_var_local_noatime();
    let n_bloat = pausar_servicos_bloat();
    garantir_daemon_input_boost();

    let resumo = format!(
        "Supervisor nativo aplicado: kernel={n_kernel} parametros, var_local_noatime={remount_ok}, bloat_pausados={n_bloat}"
    );
    registrar_log(&resumo);

    if aguardar_guard_s > 0 {
        thread::sleep(Duration::from_secs(aguardar_guard_s));
        let vitais_ok = verificar_servicos_vitais();
        if vitais_ok {
            let _ = fs::remove_file(FLAG_BOOT_PENDENTE);
            registrar_log("Boot Guard confirmado: todos os servicos vitais estaveis.");
        } else {
            registrar_log("Boot Guard: falha em servico vital detectada; flag mantida para proximo boot seguro.");
        }
    } else {
        let _ = fs::remove_file(FLAG_BOOT_PENDENTE);
    }

    Ok(resumo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lista_debloat_nunca_contem_servicos_vitais() {
        for vital in SERVICOS_VITAIS {
            assert!(!SERVICOS_DEBLOAT.contains(&vital));
            assert!(!SERVICOS_DEBLOAT_EXTRA.contains(&vital));
        }
    }
}
