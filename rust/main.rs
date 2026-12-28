//! Executável CLI 100% `pt-BR` do motor nativo `kindle-reader-fb` (`/dev/fb0` + `Page-Ahead N+1`).

use kindle_reader_fb::documento::{livro_demonstracao_pt_br, DocumentoPaginado};
use kindle_reader_fb::epdc_fb::{ALTURA_FB_PADRAO, DispositivoEpdcFb, LARGURA_FB_PADRAO};
use kindle_reader_fb::input_evdev::AcaoLeitor;
use kindle_reader_fb::{EstadoPosicaoLeitura, SessaoLeitorFb};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(target_os = "linux")]
static SINAL_ENCERRAMENTO: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "linux")]
extern "C" fn tratador_sinal_posix(_sig: libc::c_int) {
    SINAL_ENCERRAMENTO.store(true, Ordering::SeqCst);
}

#[cfg(target_os = "linux")]
fn instalar_tratadores_sinal() {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = tratador_sinal_posix as *const () as usize;
        libc::sigemptyset(&mut sa.sa_mask);
        sa.sa_flags = 0;
        let _ = libc::sigaction(libc::SIGINT, &sa, std::ptr::null_mut());
        let _ = libc::sigaction(libc::SIGTERM, &sa, std::ptr::null_mut());
    }
}

/// Garante instância única do shell via `flock(LOCK_EX | LOCK_NB)` no kernel Linux,
/// impedindo que duas instâncias concorram por `/dev/fb0` e `/dev/input/event2`.
#[cfg(target_os = "linux")]
fn adquirir_trava_instancia_unica() -> Result<std::fs::File, String> {
    use std::os::unix::io::AsRawFd;
    let arq = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .open("/var/run/kindle-reader-fb.lock")
        .map_err(|e| format!("Falha ao abrir lockfile: {e}"))?;
    let rc = unsafe { libc::flock(arq.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        return Err("Outra instancia do kindle-reader-fb ja esta ativa.".to_string());
    }
    Ok(arq)
}

fn exibir_ajuda() {
    println!(
        "\
kindle-reader-fb v1.0.0 — Leitor Ultraleve E-Ink Direto em /dev/fb0 (Y8 + Page-Ahead Buffering N+1)

USO:
  kindle-reader-fb [--arquivo <livro.txt>] [OPÇÕES]

OPÇÕES:
  --arquivo <caminho.txt>       Caminho do livro UTF-8 para leitura (usa obra demo pt-BR se omitido)
  --fb <dispositivo>            Dispositivo framebuffer Linux [padrão: /dev/fb0]
  --escala-fonte <2..5>         Escala tipográfica para o painel 300 ppi [padrão: 3]
  --paginas-full-refresh <N>    Intervalo de páginas entre limpezas GC16 completas [padrão: 12]
  --forcar-y8                   Solicita reconfiguração 8-bit grayscale Y8 em /dev/fb0
  --simulacao                   Executa em backbuffer Y8 em memória (headless, seguro em Windows/CI)
  --simulacao-passos <N>        Simula N viradas de página e menu DU emitindo telemetria JSON
  --ajuda, -h, --help           Exibe este guia em Português do Brasil"
    );
}

fn main() {
    if let Err(erro) = executar_cli() {
        eprintln!("[ERRO kindle-reader-fb] {erro}");
        process::exit(1);
    }
}

fn executar_cli() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut caminho_arquivo: Option<PathBuf> = None;
    let mut caminho_fb = "/dev/fb0".to_string();
    let mut escala_fonte: usize = 3;
    let mut intervalo_full: usize = 12;
    let mut forcar_y8 = false;
    let mut modo_simulacao = !cfg!(target_os = "linux");
    let mut simulacao_passos: usize = 4;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--ajuda" | "-h" | "--help" => {
                exibir_ajuda();
                return Ok(());
            }
            "--arquivo" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or_else(|| "Informe o caminho do livro UTF-8 após --arquivo".to_string())?;
                caminho_arquivo = Some(PathBuf::from(v));
            }
            "--fb" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or_else(|| "Informe o dispositivo (ex.: /dev/fb0) após --fb".to_string())?;
                caminho_fb = v.clone();
            }
            "--escala-fonte" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or_else(|| "Informe um valor entre 2 e 5 após --escala-fonte".to_string())?;
                escala_fonte = v
                    .parse::<usize>()
                    .map_err(|_| format!("Escala inválida: '{v}'"))?
                    .clamp(2, 5);
            }
            "--paginas-full-refresh" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or_else(|| "Informe a quantidade de páginas após --paginas-full-refresh".to_string())?;
                intervalo_full = v
                    .parse::<usize>()
                    .map_err(|_| format!("Número inválido: '{v}'"))?
                    .max(1);
            }
            "--forcar-y8" => {
                forcar_y8 = true;
            }
            "--simulacao" => {
                modo_simulacao = true;
            }
            "--simulacao-passos" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or_else(|| "Informe o número de passos após --simulacao-passos".to_string())?;
                simulacao_passos = v
                    .parse::<usize>()
                    .map_err(|_| format!("Valor inválido para --simulacao-passos: '{v}'"))?;
                modo_simulacao = true;
            }
            "--indexar" => {
                i += 1;
                let pasta = args
                    .get(i)
                    .ok_or_else(|| "Informe o diretório após --indexar".to_string())?;
                let cat = kindle_reader_fb::indexador_rapido::indexar_biblioteca_rapida(
                    std::path::Path::new(pasta),
                )?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&cat).map_err(|e| e.to_string())?
                );
                return Ok(());
            }
            "--seletor-boot" => {
                // Exibe a tela exclusiva de escolha ao ligar/reiniciar:
                // Exit code 10 = Interface Otimizada (Rust OS) | Exit code 20 = Interface Amazon
                let mut fb = if !cfg!(target_os = "linux") {
                    DispositivoEpdcFb::novo_simulado()
                } else {
                    DispositivoEpdcFb::abrir_hardware(&caminho_fb, forcar_y8)?
                };
                let mut buf = vec![0xFFu8; fb.largura() * fb.altura()];
                kindle_reader_fb::shell_fb::desenhar_tela_seletor_boot(
                    &mut buf,
                    fb.largura(),
                    fb.altura(),
                );
                let _ = fb.apresentar_regiao_y8(
                    &buf,
                    kindle_reader_fb::epdc_fb::MxcfbRect::tela_inteira(
                        fb.largura() as u32,
                        fb.altura() as u32,
                    ),
                    kindle_reader_fb::epdc_fb::ModoWaveformEpdc::Gc16PaginaCompleta,
                    true,
                );
                #[cfg(target_os = "linux")]
                {
                    use kindle_reader_fb::input_evdev::{
                        ColetorEvdevLinux, ABS_MT_POSITION_Y, ABS_MT_TRACKING_ID, ABS_Y,
                        BTN_TOUCH, EV_ABS, EV_KEY,
                    };
                    instalar_tratadores_sinal();
                    let cal = kindle_reader_fb::shell_fb::CalibracaoTouch::detectar_hardware(
                        fb.largura(),
                        fb.altura(),
                    );
                    let coletor = ColetorEvdevLinux::abrir_dispositivos_padrao();
                    let mut y_atual = 0i32;
                    let mut ativo = false;
                    while !SINAL_ENCERRAMENTO.load(Ordering::Relaxed) {
                        let rajada = coletor.aguardar_e_drenar_rajada(2000);
                        for ev in &rajada {
                            match ev.tipo {
                                EV_ABS if ev.codigo == ABS_Y || ev.codigo == ABS_MT_POSITION_Y => {
                                    y_atual = cal.mapear_y(ev.valor, fb.altura());
                                }
                                EV_ABS if ev.codigo == ABS_MT_TRACKING_ID => {
                                    if ev.valor >= 0 {
                                        ativo = true;
                                    } else if ativo {
                                        ativo = false;
                                        if y_atual >= 200 && y_atual < 760 {
                                            process::exit(10); // Rust OS
                                        } else if y_atual >= 780 {
                                            process::exit(20); // Amazon
                                        }
                                    }
                                }
                                EV_KEY if ev.codigo == BTN_TOUCH => {
                                    if ev.valor == 1 {
                                        ativo = true;
                                    } else if ev.valor == 0 && ativo {
                                        ativo = false;
                                        if y_atual >= 200 && y_atual < 760 {
                                            process::exit(10); // Rust OS
                                        } else if y_atual >= 780 {
                                            process::exit(20); // Amazon
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                return Ok(());
            }
            "--shell" | "--shell-simulacao" => {
                let eh_sim = args[i] == "--shell-simulacao" || !cfg!(target_os = "linux");
                i += 1;
                let pasta = args
                    .get(i)
                    .ok_or_else(|| "Informe o diretório de livros após --shell".to_string())?;
                #[cfg(target_os = "linux")]
                let _trava_instancia = if !eh_sim {
                    instalar_tratadores_sinal();
                    Some(adquirir_trava_instancia_unica()?)
                } else {
                    None
                };
                let mut fb = if eh_sim {
                    DispositivoEpdcFb::novo_simulado()
                } else {
                    DispositivoEpdcFb::abrir_hardware(&caminho_fb, forcar_y8)?
                };
                let mut shell = kindle_reader_fb::shell_fb::EstadoShellFb::iniciar(
                    std::path::Path::new(pasta),
                    fb.largura(),
                    fb.altura(),
                )?;
                shell.apresentar(
                    &mut fb,
                    kindle_reader_fb::epdc_fb::ModoWaveformEpdc::Gc16PaginaCompleta,
                )?;
                if eh_sim {
                    shell.executar_acao(
                        &mut fb,
                        kindle_reader_fb::shell_fb::AcaoShell::ProximaPagina,
                        true,
                    )?;
                    shell.executar_acao(
                        &mut fb,
                        kindle_reader_fb::shell_fb::AcaoShell::VoltarAmazon,
                        true,
                    )?;
                    println!(
                        "{{\"modo\":\"shell_fb_grade_3x3\",\"livros\":{},\"capas_kcov_renderizadas\":{},\"indexacao_ms\":{:.2},\"render_tela_ms\":{:.2},\"touch_x\":[{},{}],\"touch_y\":[{},{}],\"refreshes_du\":{},\"refreshes_gc16\":{}}}",
                        shell.catalogo.total_livros,
                        shell.capas_carregadas_ultima_tela,
                        shell.catalogo.tempo_ms,
                        shell.ultimo_render_ms,
                        shell.calibracao.x_min,
                        shell.calibracao.x_max,
                        shell.calibracao.y_min,
                        shell.calibracao.y_max,
                        fb.estatisticas.refreshes_du,
                        fb.estatisticas.refreshes_gc16_completo,
                    );
                    return Ok(());
                }
                #[cfg(target_os = "linux")]
                {
                    use kindle_reader_fb::input_evdev::ColetorEvdevLinux;
                    use std::time::{Duration, Instant};

                    instalar_tratadores_sinal();
                    // Aplica automaticamente o perfil salvo pelo usuário (Ultra Econômico / Balanceado / Ultrarrápido)
                    kindle_reader_fb::shell_fb::aplicar_perfil_desempenho(
                        shell.estado_bib.perfil_desempenho,
                    );
                    kindle_reader_fb::shell_fb::garantir_touch_destravado();

                    let mut coletor = ColetorEvdevLinux::abrir_dispositivos_padrao();
                    let mut capa_estava_fechada = kindle_reader_fb::shell_fb::capa_magnetica_fechada();
                    let mut ultima_atividade = Instant::now();
                    let mut brilho_antes_dim: Option<i32> = None;

                    while !shell.encerrado && !SINAL_ENCERRAMENTO.load(Ordering::Relaxed) {
                        // Timeout dinâmico conforme o perfil (Ultra Eco: 3000ms | Bal: 1500ms | Rapido: 1000ms)
                        let poll_ms = shell.estado_bib.perfil_desempenho.poll_timeout_ms();
                        let rajada = coletor.aguardar_e_drenar_rajada(poll_ms);
                        if !rajada.is_empty() {
                            ultima_atividade = Instant::now();
                            // Restaura LEDs instantaneamente ao primeiro toque se Auto-Dim apagou
                            if let Some(b_ant) = brilho_antes_dim.take() {
                                kindle_reader_fb::shell_fb::definir_brilho_absoluto(b_ant);
                            }
                            let acao = shell.processar_rajada_evdev(&rajada);
                            shell.executar_acao(&mut fb, acao, false)?;
                        }

                        // Pós-retorno do KOReader: descarta 100% do ring-buffer evdev acumulado
                        // durante a leitura, eliminando reabertura fantasma em loop!
                        if shell.voltou_do_koreader {
                            shell.voltou_do_koreader = false;
                            coletor = ColetorEvdevLinux::abrir_dispositivos_padrao();
                            let _ = coletor.aguardar_e_drenar_rajada(150);
                            shell.resetar_estado_entrada_pos_resume();
                            ultima_atividade = Instant::now();
                            continue;
                        }

                        // Pós-resume de PM_SUSPEND_MEM: reabre evdev, drena eventos residuais
                        // do botão Power de despertar e ativa janela monotônica de 2s contra re-suspensão!
                        if shell.acordou_de_repouso {
                            shell.acordou_de_repouso = false;
                            brilho_antes_dim = None;
                            kindle_reader_fb::shell_fb::garantir_touch_destravado();
                            coletor = ColetorEvdevLinux::abrir_dispositivos_padrao();
                            let _ = coletor.aguardar_e_drenar_rajada(200);
                            shell.resetar_estado_entrada_pos_resume();
                            shell.ignorar_power_ate =
                                Some(Instant::now() + Duration::from_millis(2000));
                            ultima_atividade = Instant::now();
                            capa_estava_fechada = kindle_reader_fb::shell_fb::capa_magnetica_fechada();
                            continue;
                        }

                        // Auto-Dim dos LEDs frontais conforme o perfil (60s / 120s / 300s)
                        let auto_dim_s = shell.estado_bib.perfil_desempenho.auto_dim_segundos();
                        if brilho_antes_dim.is_none() && ultima_atividade.elapsed().as_secs() >= auto_dim_s {
                            let (cur_b, _) = kindle_reader_fb::shell_fb::ler_brilho_atual();
                            if cur_b > 0 {
                                brilho_antes_dim = Some(cur_b);
                                kindle_reader_fb::shell_fb::definir_brilho_absoluto(0);
                            }
                        }

                        // Sensor magnético da capa fechada -> entra em repouso profundo (PM_SUSPEND_MEM)
                        let fechada_agora = kindle_reader_fb::shell_fb::capa_magnetica_fechada();
                        if fechada_agora && !capa_estava_fechada {
                            if let Some(b_ant) = brilho_antes_dim.take() {
                                kindle_reader_fb::shell_fb::definir_brilho_absoluto(b_ant);
                            }
                            shell.executar_acao(
                                &mut fb,
                                kindle_reader_fb::shell_fb::AcaoShell::EntrarRepouso,
                                false,
                            )?;
                            continue;
                        }
                        capa_estava_fechada = fechada_agora;

                        // Inatividade: 5 min (300 s) na Tela de Senha OU timeout_tela_min na Biblioteca
                        let limite_s: u64 = if shell.bloqueio_ui.ativo {
                            300
                        } else {
                            (shell.timeout_tela_min as u64).saturating_mul(60).max(300)
                        };
                        if ultima_atividade.elapsed().as_secs() >= limite_s {
                            if let Some(b_ant) = brilho_antes_dim.take() {
                                kindle_reader_fb::shell_fb::definir_brilho_absoluto(b_ant);
                            }
                            shell.executar_acao(
                                &mut fb,
                                kindle_reader_fb::shell_fb::AcaoShell::EntrarRepouso,
                                false,
                            )?;
                        }
                    }
                }
                return Ok(());
            }
            "--desinstalar" => {
                eprintln!(
                    "[kindle-reader-fb] Binário isolado sem instalação no sistema. Utilize a opção Desinstalar do aplicativo principal ou extensão KUAL."
                );
                return Ok(());
            }
            outro => {
                return Err(format!(
                    "Opção desconhecida: '{outro}'. Use --ajuda para listar os parâmetros."
                ));
            }
        }
        i += 1;
    }

    let (titulo, conteudo_utf8, caminho_estado) = if let Some(arq) = &caminho_arquivo {
        let texto = fs::read_to_string(arq)
            .map_err(|e| format!("Falha ao ler arquivo UTF-8 '{}': {e}", arq.display()))?;
        let nome = arq
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Livro")
            .to_string();
        let estado = arq.with_extension("posicao_leitor.json");
        (nome, texto, Some(estado))
    } else {
        ("Guia Técnico E-Ink PW4".to_string(), livro_demonstracao_pt_br(), None)
    };

    let mut pagina_inicial = 0usize;
    if let Some(est_path) = &caminho_estado {
        if let Ok(bytes) = fs::read(est_path) {
            if let Ok(est) = serde_json::from_slice::<EstadoPosicaoLeitura>(&bytes) {
                pagina_inicial = est.pagina_atual;
                escala_fonte = est.escala_fonte.clamp(2, 5);
            }
        }
    }

    let fb = if modo_simulacao {
        DispositivoEpdcFb::novo_simulado()
    } else {
        DispositivoEpdcFb::abrir_hardware(&caminho_fb, forcar_y8)?
    };

    let doc = DocumentoPaginado::carregar_de_texto(
        titulo,
        conteudo_utf8,
        fb.largura().max(LARGURA_FB_PADRAO),
        fb.altura().max(ALTURA_FB_PADRAO),
        escala_fonte,
    );

    let mut sessao = SessaoLeitorFb::iniciar(fb, doc, pagina_inicial, intervalo_full)?;

    if modo_simulacao {
        // Execução headless determinística para validação em segundo plano
        sessao.executar_acao(AcaoLeitor::AlternarMenuRapido)?;
        sessao.executar_acao(AcaoLeitor::AlternarMenuRapido)?;
        for _ in 0..simulacao_passos {
            if sessao.pagina_atual + 1 < sessao.doc.total_paginas() {
                sessao.executar_acao(AcaoLeitor::ProximaPagina { passos: 1 })?;
            } else if sessao.pagina_atual > 0 {
                sessao.executar_acao(AcaoLeitor::PaginaAnterior { passos: 1 })?;
            }
        }
        if let Some(est_path) = &caminho_estado {
            let _ = sessao.salvar_estado_atomico(est_path);
        }
        println!(
            "{{\"modo\":\"simulacao_headless\",\"paginas_totais\":{},\"pagina_final\":{},\"acertos_page_ahead_n1\":{},\"prerenderizacoes_especulativas\":{},\"refreshes_du\":{},\"refreshes_gc16_parcial\":{},\"refreshes_gc16_completo\":{}}}",
            sessao.doc.total_paginas(),
            sessao.pagina_atual + 1,
            sessao.motor_paginas.telemetria.acertos_especulativos_n_mais_1,
            sessao.motor_paginas.telemetria.prerenderizacoes_especulativas,
            sessao.fb.estatisticas.refreshes_du,
            sessao.fb.estatisticas.refreshes_gc16_parcial,
            sessao.fb.estatisticas.refreshes_gc16_completo,
        );
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    {
        use kindle_reader_fb::input_evdev::ColetorEvdevLinux;
        instalar_tratadores_sinal();
        let coletor = ColetorEvdevLinux::abrir_dispositivos_padrao();
        if !coletor.possui_dispositivos() {
            return Err(
                "Nenhum dispositivo /dev/input/eventX acessível (verifique permissões ou execute com --simulacao)."
                    .to_string(),
            );
        }

        eprintln!(
            "[kindle-reader-fb] Leitor iniciado em {}x{} Y8 ({} páginas). Toque no topo para Menu DU.",
            sessao.fb.largura(),
            sessao.fb.altura(),
            sessao.doc.total_paginas()
        );

        while !sessao.encerrado && !SINAL_ENCERRAMENTO.load(Ordering::Relaxed) {
            let rajada = coletor.aguardar_e_drenar_rajada(500);
            if !rajada.is_empty() {
                sessao.processar_eventos(&rajada)?;
            }
        }

        if let Some(est_path) = &caminho_estado {
            if let Err(e) = sessao.salvar_estado_atomico(est_path) {
                eprintln!("[AVISO kindle-reader-fb] Não foi possível salvar progresso: {e}");
            }
        }
        eprintln!("[kindle-reader-fb] Encerramento limpo concluído.");
    }

    Ok(())
}
