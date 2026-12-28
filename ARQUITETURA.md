# Arquitetura Modular do Kindle Rust OS (`kindle-reader-fb`)

Este documento descreve a separação em camadas adotada para manter o código-fonte modular, determinístico, livre de conflitos entre responsabilidades e fácil de evoluir sem regressões.

## Mapa de Camadas

```text
+-------------------------------------------------------------------+
| 5. Entrypoint & Ciclo de Vida (main.rs)                           |
|    - CLI, trava de instância única (flock), sinais SIGINT/SIGTERM |
|    - Loop de eventos, Auto-Dim dinâmico e timeout de inatividade  |
+-------------------------------------------------------------------+
| 4. Telas e Interface do Usuário                                   |
|    - shell_fb.rs     : Orquestrador da Biblioteca 3x3 / Lista     |
|                        (sem ícones) e Seletor Exclusivo de Boot   |
|    - busca_ui.rs     : Pesquisa incremental (>= 3 letras, pt-BR)  |
|                        com teclado QWERTY e abertura direta       |
|    - bloqueio_ui.rs  : Tela de Senha, Alt.Senha e Formatação      |
|    - config_ui.rs    : 13 abas/cartões exclusivos (2 páginas),    |
|                        3 Perfis de Desempenho, Clippings e Sobre  |
|    - wifi_ui.rs      : Gerenciador Wi-Fi (wpa_cli) + QWERTY       |
+-------------------------------------------------------------------+
| 3. Motor Gráfico E-Ink & Capas (100% inteiros / zero float)       |
|    - ui_moderna.rs   : Cartões Aero, Q16 Bayer 4x4, pílulas,      |
|                        toggles ON/OFF e centralização exata       |
|    - capas_kcov.rs   : Hash FNV-1a, decodificador Y4 (.kcov),     |
|                        Display Cover 3x e inversão NEON 16B       |
|    - tipografia.rs   : Rasterizador bitmap UTF-8 pt-BR (8x12)     |
|    - page_ahead.rs   : Pré-renderização especulativa N+1          |
+-------------------------------------------------------------------+
| 2. Dados, Catálogo e Persistência Atômica                         |
|    - indexador_rapido.rs : Leitura <= 40 KiB/arquivo + mtime      |
|    - biblioteca_ext.rs   : PerfilDesempenho, ordenação (DataEnv), |
|                            última página lida (.sdr) e Clippings  |
|    - documento.rs        : Paginador UTF-8 nativo                 |
+-------------------------------------------------------------------+
| 1. Camada de Hardware, Kernel & Energia (Kindle PW4 / i.MX6SLL)   |
|    - hardware_pw4.rs : sysfs backlight/bateria/Wi-Fi/Hall,        |
|                        /proc/touch lock/unlock, cpufreq perfis,   |
|                        PM_SUSPEND_MEM e inicialização KOReader    |
|    - epdc_fb.rs      : /dev/fb0 (mmap Y8) + ioctl MXCFB (DU/GC16) |
|    - input_evdev.rs  : /dev/input/event0..2 + coalescência        |
+-------------------------------------------------------------------+
```

## Regras de Isolamento (Anti-Conflito)
1. **Nenhum módulo de UI (`config_ui`, `wifi_ui`, `bloqueio_ui`, `shell_fb`) escreve diretamente em `cpufreq`, `/sys/power/state` ou `/proc/touch`**: toda operação de silício/energia passa exclusivamente por `hardware_pw4.rs`.
2. **Nenhuma função gráfica de `ui_moderna.rs` aloca no *heap* no caminho comum**: usa ponto fixo `Q16`, tabela de cantos `O(r)` na *stack* e `Cow<'a, str>`.
3. **Persistência sempre atômica**: `.tmp` + `rename` em `biblioteca_ext.rs`, `config_ui.rs` e `bloqueio_ui.rs`.
4. **Instância única garantida pelo kernel**: `flock(LOCK_EX | LOCK_NB)` em `/var/run/kindle-reader-fb.lock` (`main.rs`), impedindo concorrência em `/dev/fb0` e `/dev/input/event2`.
5. **Exclusividade de interface (`scripts/modo_ultra_rapido.sh`)**: `stop lab126_gui` + `stop x` ao entrar no Rust OS; `start x && sleep 2 && start lab126_gui` no `trap` ao voltar para a interface Amazon.
