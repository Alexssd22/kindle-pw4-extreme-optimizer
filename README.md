# ⚡ Kindle PW4 Extreme Optimizer (Paperwhite 4 / 10ª Ger. — `rex`)

> **Engenharia de Sistemas em Baixo Nível (Rust ARMv7 + Kernel + Energia + E-Ink) para extrair o máximo desempenho e autonomia de bateria do Kindle Paperwhite 4 com segurança e reversibilidade total.**
>
> **Low-Level Systems Engineering (Rust ARMv7 + Kernel + Power + E-Ink) to squeeze maximum speed and battery life out of the Kindle Paperwhite 4 safely and reversibly.**

> **📖 Guia Completo de Acesso Total (Manual Cirúrgico):** Para ver o passo a passo completo de como obter acesso total real (`uid=0`) ao Kindle (gates G0–G10, backups B1/B1b/B2, SpiderCat, solução `noexec` em `/var/local`, protocolo KRPC v1 e armadilhas reais), leia o documento **[Relatorio_Acesso_Total_Kindle.md](Relatorio_Acesso_Total_Kindle.md)**. Para o mapa modular em 5 camadas do código-fonte Rust, veja **[ARQUITETURA.md](ARQUITETURA.md)**.
>
> **📖 Full Root Access Manual & Architecture:** For the complete step-by-step surgical guide on obtaining full access (`uid=0`) to the Kindle, read **[Relatorio_Acesso_Total_Kindle.md](Relatorio_Acesso_Total_Kindle.md)**. For the 5-layer modular Rust architecture map, see **[ARQUITETURA.md](ARQUITETURA.md)**.

---

## 📌 Resumo Executivo (`pt-BR`) | Executive Summary (`en-US`)

### 🇧🇷 Resumo (`pt-BR`)
Este projeto documenta e fornece as ferramentas de engenharia de sistemas usadas para otimizar um **Kindle Paperwhite 4 (10ª Geração, 2018, SoC NXP `i.MX6SLL` single-core Cortex-A9, 512 MB RAM, PMIC `BD71827`)** sem alterar partições de boot protegidas por HABv4 Secure Boot. Com debloat cirúrgico de **26 serviços não-vitais**, ajuste de kernel/eMMC/VM, reprocessamento de PDFs RGB para escala de cinza E-Ink Carta, calibração do KOReader (`SIGSTOP`/`SIGCONT` seguro) e reescrita de componentes críticos em **Rust estático ARMv7** (supervisor de boot em `0,780 s`, indexador de biblioteca em `84,78 ms` e micro-kernels de imagem sem divisão inteira `__aeabi_uidiv` a `15,0 ms/página`), alcançamos:
* **`-44,9%` de consumo elétrico** em repouso ativo (`96,13 mA → 53,00–53,67 mA` no sensor físico `BD71827`);
* **`+9,9%` de RAM livre** (`208,38 MB → 228,94 MB`);
* **`+6,8%` em IOPS 4K** e **`+6,9%` menor latência 4K** na memória interna eMMC;
* **`-12,2%` no peso da biblioteca** (`2.681` imagens RGB convertidas para Grayscale E-Ink);
* **100% reversível** via Boot Guard de `60 s`, sentinela USB `MODO_SEGURO` e backups `SHA-256`.

### 🇺🇸 Summary (`en-US`)
This project documents and provides the low-level systems engineering tools used to optimize a **Kindle Paperwhite 4 (10th Gen, 2018, NXP `i.MX6SLL` single-core Cortex-A9 SoC, 512 MB RAM, `BD71827` PMIC)** without touching HABv4 Secure Boot signed partitions. Combining surgical debloating of **26 non-vital daemons**, Linux kernel/eMMC/VM tuning, RGB-to-E-Ink Grayscale PDF optimization, safe KOReader calibration (`SIGSTOP`/`SIGCONT`), and **static ARMv7 Rust** rewrites (native boot supervisor in `0.780 s`, library indexer in `84.78 ms`, and division-free E-Ink image micro-kernels at `15.0 ms/page`), we achieved:
* **`-44.9%` active-idle power draw** (`96.13 mA → 53.00–53.67 mA` measured on the `BD71827` PMIC);
* **`+9.9%` more available RAM** (`208.38 MB → 228.94 MB`);
* **`+6.8%` 4K random IOPS** and **`+6.9%` lower 4K p50 latency** on internal eMMC;
* **`-12.2%` library footprint** (`2,681` RGB images converted to native E-Ink Grayscale);
* **100% reversible** via a `60 s` Dead Man's Switch Boot Guard, USB `MODO_SEGURO` sentinel, and `SHA-256` verified backups.

---

## 📊 Resultados Medidos no Hardware | Hardware Benchmark Results

| Métrica / Metric | Original (Stock) | Otimizado / Optimized | Ganho / Gain |
| :--- | :---: | :---: | :---: |
| **Consumo em repouso ativo (`BD71827`)** / Active-idle draw | `96,13 mA` (`374,4 mW`) | **`53,00–53,67 mA`** (`~207 mW`) | **`-44,9%`** |
| **RAM disponível (`MemAvailable`) — Modo Amazon vs Rust OS** / Available RAM | `208,38 MB` (Amazon) | **`228,94 MB`** (Amazon) / **`395,5 MB`** (Rust OS) | **`+9,9%`** / **`80,6%` RAM livre** |
| **Serviços de bloat pausados** / Non-vital daemons stopped | `0` | **`26`** (+ `stop x`/`lab126_gui`/`phd`/`tmd` no Rust OS) | Zero spam de nuvem / Xorg |
| **eMMC 4K Aleatório** / Random 4K IOPS & p50 latency | `5.481 IOPS` / `180,8 µs` | **`5.853 IOPS`** / **`168,3 µs`** | **`+6,8%`** / **`+6,9%`** |
| **eMMC Leitura Sequencial** / Sequential Read | `97,60 MiB/s` | **`100,44 MiB/s`** | **`+2,9%`** |
| **Aplicação de tuning no boot** / Boot tuning runtime | Scripts shell (`~3–5 s`) | **Rust Supervisor (`0,780 s`)** | Zero shell `fork/exec` |
| **Indexação da biblioteca (24 arquivos)** / Indexing | Java `cvm` (tens of s) | **Rust (`55–58 ms`)** | **> 100× faster** |
| **Renderização Y8 `1072×1448`** / Y8 Page Pipeline | `__aeabi_uidiv` scalar | **LUT L1 + Fixed-Point + NEON (`15,0 ms/pág`)** | Zero integer division + SIMD |
| **Interface Nativa Rust Aero (`Kindle Rust OS`, `/dev/fb0`)** / Modern Aero UI | Java `cvm` + React Native (`1,5–4 s`, ~220 MB) | **`4,03 ms` (`ondemand`) / `7,08 ms` (`396 MHz`) — `2,75 MB` `VmRSS`** | **3 perfis: Ultra Eco / Bal / Rápido** |

---

## 🔬 Arquitetura e Dados Técnicos (`pt-BR`)

### Hardware-Alvo e Restrições Físicas
* **SoC:** NXP `i.MX6SLL` (ARMv7 Cortex-A9, 1 núcleo, `vfpv3/vfpd32/neon`, **sem instrução de divisão inteira `sdiv`/`udiv`**).
* **OPPs de CPU nativos (DTB):** Apenas `396000 kHz` (`396 MHz`) e `996000 kHz` (`996 MHz`).
* **Memória:** `512 MB LPDDR3` (`~502 MB` úteis + `/dev/zram0` de `128 MB` já habilitado no firmware `5.18.x`).
* **Armazenamento:** eMMC interno em `/dev/mmcblk1` (`rootfs` montado `ro`; partição de estado `/var/local` em `ext3`/`ext4` com `barrier=1`).
* **PMIC e Bateria:** ROHM `BD71827` (`/sys/class/power_supply/bd71827_bat/`), bateria Li-Po nominal `~1.500 mAh`.
* **Tela:** E-Ink Carta `1072×1448` (`300 ppi`, 16 tons de cinza `Y4`/`Y8`, controlador `imx_epdc_v2_fb`).
* **HABv4 Secure Boot:** Fundido no silício (`OCOTP SEC_CONFIG` fechado). **Nunca** modifique `u-boot`, `uImage` ou partições `mmcblk1boot0/1` — isso causa *hard-brick* irreversível. Todas as otimizações deste guia operam com segurança **em espaço de usuário pós-boot**.

### Por que o Kindle 10 fica lento e consome bateria?
1. **Pilha de UI pesada em 1 núcleo:** A interface padrão empilha Java (`cvm`, ~113 MB) + React Native (`KPPMainApp`, ~61 MB) + WebKit (`pillow`) + X11 (`Xorg` + `awesome`) ≈ `220 MB` de RAM.
2. **26+ *daemons* em segundo plano:** Telemetria (`fastmetrics`, `minerva*`, `perfd`, `demd`), loja (`stored`, `mesquite`, `tmd`, `todo`), Bluetooth/áudio (`btfd`, `playermgr`), OTA (`otaupd`, `otav3`) e jobs periódicos (`poll_daemons`, `contentpackd`, `dynconfig`, `dpmd`, `rcm`, `archive`, `iohwlogs`, `printklogs`).
3. **Wi-Fi SDIO (`mmc0:0001:2`):** Na auditoria de `/sys/kernel/debug/wakeup_sources`, o rádio Wi-Fi acumulou **`95.087` interrupções**, impedindo `busfreq` de descer e bloqueando *Deep Sleep* (`PM_SUSPEND_MEM`).
4. **PDFs com milhares de imagens RGB:** Obrigam o único núcleo Cortex-A9 a decodificar e converter RGB→Cinza em tempo real a cada virada de página.
5. **Divisões inteiras em software (`__aeabi_uidiv`):** Como o Cortex-A9 não possui `sdiv`/`udiv`, cada divisão por pixel vira ~40 ciclos extras em função de biblioteca.

---

## 🛠️ Passo a Passo Completo (`pt-BR`)

> **Pré-requisito:** Este guia assume que o proprietário já possui acesso root/shell no próprio aparelho (nenhum código de exploit é distribuído neste repositório).

### Passo 0 — Como foi obtido o Acesso Total e Preparado o Ambiente (Resumo da Sessão de Engenharia)
Antes de aplicar qualquer otimização de kernel ou energia, o ambiente foi preparado em 4 etapas rigorosas de engenharia:
1. **Backup B1 (USB) + Snapshot Pré-Modificação:** Cópia integral de `211/211` arquivos (`77` diretórios, `304,46 MiB`) da partição USB do Kindle com verificação `SHA-256` e cabeçalho FAT32 preservado.
2. **Habilitação de Acesso Root (`uid=0`) no Firmware `5.18.1.1.1`:** Utilizando ferramentas públicas da comunidade de *modding* do Kindle compatíveis com a linha `5.18.x` (consulte a documentação oficial da comunidade no [Kindle Modding Wiki](https://kindlemodding.org/)), foi obtido acesso `uid=0` no aparelho, seguida imediatamente pela limpeza de arquivos temporários de espaço (`fill_disk`) e criação do bloqueio anti-OTA (`/mnt/us/update.bin.tmp.partial`) para impedir que atualizações automáticas da Amazon sobrescrevessem o ambiente.
3. **Backup B2 (Dump Bruto das 11 Partições Internas eMMC):** Com acesso root ativo, todas as `11/11` partições internas (`/dev/mmcblk1boot0`, `boot1` e `mmcblk1p1` até `p9`, totalizando `1,12 GB`) foram copiadas integralmente para o PC com verificação `SHA-256` individual de cada partição, garantindo restauração integral em caso de falha.
4. **Controle a Distância Inerte Sob Demanda (`kindle-remoted` / `KRPC v1`):** Para administrar o aparelho com segurança sem deixar SSH/daemons abertos drenando bateria:
   * Foi compilado um micro-daemon estático em Rust ARMv7 (`-C target-cpu=cortex-a9`) instalado em `/var/local/kindle-controle/bin/kindle-remoted`.
   * O daemon permanece **100% desligado** (`0% CPU / 0 B RAM`) no uso normal e só é iniciado quando o usuário toca em `lancar_controle_distancia.sh` na Biblioteca.
   * Toda comunicação usa o protocolo binário `KRPC v1` sobre TCP com autenticação mútua por chave de pareamento de 32 bytes (`HMAC-SHA256`, jamais versionada ou compartilhada).
   * Ao término de cada manutenção, o comando RPC `StopDaemon` encerra o processo imediatamente e a porta é verificada como fechada.
5. **Descobertas Forenses de Hardware desta Etapa:**
   * Bloco eMMC interno real é `/dev/mmcblk1` (não `mmcblk0`);
   * `/dev/zram0` (`128 MB`) já vem ativo nativamente no firmware `5.18.1.1.1`;
   * O diretório `ondemand` fica em `/sys/devices/system/cpu/cpufreq/ondemand/` (global);
   * Apenas 2 OPPs existem no DTB de fábrica (`396 MHz` e `996 MHz`), exigindo autodetecção de `cpuinfo_min_freq` nos daemons em Rust.

### Passo 1 — Backups Integrais Verificados por `SHA-256` (Obrigatório)
Antes de qualquer alteração:
1. **Backup B1 (USB):** Copie 100% da partição USB do Kindle para o PC e gere um manifesto `SHA-256` de todos os arquivos.
2. **Backup B2 (Partições Internas eMMC):** Com acesso root, faça o dump bruto (`dd`) de `/dev/mmcblk1boot0`, `boot1` e `mmcblk1p1`..`p9`, validando `sha256sum` de cada imagem.

### Passo 2 — Otimização de PDFs para E-Ink Carta (`scripts/otimizar_pdfs_eink.py`)
Converta imagens RGB embutidas em PDFs pesados para escala de cinza nativa (`1072×1448` máx., preservando 100% do texto vetorial, links e contagem de páginas):
```bash
pip install pymupdf pillow
python scripts/otimizar_pdfs_eink.py "/caminho/para/documents"
```
* Limpe também o cache legado em `<KINDLE_USB>/system/pdf/` (se houver arquivos antigos) e mova arquivos auxiliares para uma pasta com `.noindex` para manter a Biblioteca limpa.

### Passo 3 — Compilação dos Binários Nativos em Rust ARMv7 Cortex-A9
Configure o target estático `musl` sem instruções ilegais (`-C target-cpu=cortex-a9`):
```bash
rustup target add armv7-unknown-linux-musleabihf
```
Em `.cargo/config.toml`:
```toml
[target.armv7-unknown-linux-musleabihf]
linker = "rust-lld"
rustflags = [
    "-C", "link-self-contained=yes",
    "-C", "target-cpu=cortex-a9",
    "-C", "target-feature=+crt-static,+neon,+vfp3,+d32",
    "-C", "relocation-model=static",
    "-C", "link-arg=--gc-sections",
    "-C", "link-arg=--strip-all",
]
```
Os módulos incluídos em `rust/` (organizados em 5 camadas independentes — veja [ARQUITETURA.md](ARQUITETURA.md)):
* **Camada 1 — Hardware, Kernel & Energia:**
  * **`rust/supervisor.rs`:** Aplica `deadline` + `read_ahead_kb=128` + `nr_requests=64` + `iostats=0` em `/dev/mmcblk1`, ajusta VM (`swappiness=10`, `vfs_cache_pressure=50`, `page-cluster=0`, `dirty_writeback_centisecs=3000`, `min_free_kbytes=6144`), remonta `/var/local` via `libc::mount(MS_REMOUNT | MS_NOATIME)` preservando `barrier=1,data=ordered`, pausa os `26` serviços não-vitais (nunca toca em `powerd`, `lipcd`, `dbus`, `framework`), implementa *Dead Man's Switch* de `60 s` e checa a sentinela USB `/mnt/us/MODO_SEGURO`.
  * **`rust/hardware_pw4.rs`:** Isola 100% do acesso ao silício/kernel do PW4 (`sysfs` de backlight, bateria, Wi-Fi e `rex_hall`, `/proc/touch lock/unlock`, `cpufreq` dos 3 perfis de desempenho, suspensão profunda `PM_SUSPEND_MEM`, `localtime_r` BRT e inicialização do KOReader).
  * **`rust/epdc_fb.rs`:** Driver `/dev/fb0` (`mmap Y8`) com `ioctl(MXCFB_SEND_UPDATE)` em `DU` (~120 ms) e `GC16` (16 tons Carta).
* **Camada 2 — Dados, Catálogo & Persistência Atômica:**
  * **`rust/indexador_rapido.rs`:** Varre toda a biblioteca lendo apenas `<= 40 KiB` por arquivo (cabeçalho + trailer) e capturando `mtime` (data de envio), indexando `24` arquivos em `~55 ms`.
  * **`rust/biblioteca_ext.rs`:** Registro e retorno automático à **última página lida** (`Pag.X | Y%` com `sync` no FAT32 e sincronização `.sdr`), `PerfilDesempenho` persistente, ordenação/filtros (`Recentes`, **`Data de envio`**, `A-Z`, `Formato`, `Não lidos`, `Lidos`), alternância **Grade `3×3` ↔ Lista (sem ícones)**, coleções offline e leitor de destaques (`My Clippings.txt`).
  * **`rust/documento.rs`:** Paginador UTF-8 nativo com quebra segura de palavras/linhas longas sem corte na margem direita.
* **Camada 3 — Motor Gráfico E-Ink & Capas:**
  * **`rust/kindle_kernels.rs`:** Micro-kernels de imagem otimizados para Cortex-A9 sem `sdiv`/`udiv` — usa LUT L1 de 256 bytes (`LUT_CARTA_Y8`) e multiplicação em ponto fixo (`/ 9` → `(* 7282) >> 16` exato para `0..2295`; `* 0.4` → `(* 26214) >> 16`).
  * **`rust/ui_moderna.rs`:** Motor gráfico moderno **Aero / Degradê / Cantos Arredondados** 100% em inteiros puros (zero float, zero `__aeabi_idiv` via ponto fixo `Q16`, *dithering* Bayer 4×4 em blocos de 4 bytes, tabela de cantos `O(r)` na *stack* e `Cow<'a, str>` zero-alocação). Inclui cartões elevados com sombra/brilho, botões pílula de `116 px` com fonte grande (`escala 3` = `36 px` e `escala 2` = `24 px` mínima), chaves deslizantes `ON/OFF` (`112×46 px`), barras de progresso em cápsula e centralização tipográfica segura (`4,03 ms` em `ondemand` / `7,08 ms` a `396 MHz`).
  * **`rust/capas_kcov.rs`:** Hash `FNV-1a`, decodificador 4-bit `.kcov`, protetor de tela *Display Cover* 3× e inversão vetorizada NEON 16B.
* **Camadas 4 e 5 — Telas & Entrypoint (`Kindle Rust OS`):**
  * **`rust/shell_fb.rs` + `rust/main.rs` + `rust/lib.rs`:** Interface/Launcher Nativo direto em `/dev/fb0` (`692,3 KiB`, `2,75 MB` `VmRSS`, 1 thread, trava de instância única no kernel via `flock`, `21/21` testes unitários com `0` warnings):
    * **Seletor Exclusivo de Boot (`scripts/modo_ultra_rapido.sh`):** escolhendo *Rust OS*, encerra `lab126_gui`, `x` (`Xorg`/`awesome`/`blanket`) e daemons de nuvem (`phd`/`tmd` via Upstart → **`398,2 MB` / `81,2%` de RAM livre**); escolhendo *Amazon*, restaura integralmente `start x` + `start lab126_gui`.
    * **Suspensão profunda nativa no PW4 (`PM_SUSPEND_MEM` + `/proc/touch`):** exibe *Display Cover* 3×, envia `lock` a `/proc/touch` antes de dormir, mantém dormindo enquanto a capa magnética (`rex_hall`) estiver fechada e, ao abrir a capa ou apertar Power, envia `unlock` a `/proc/touch` (`GTP power on → Guitar reset → Esd started`), ignora soltura órfã `(KEY_POWER, 0)` com janela monotônica `Instant` de `2 s` pós-resume e retorna à Tela de Senha com toque 100% responsivo.
    * **Dreno de buffer `evdev` pós-KOReader (`voltou_do_koreader`):** reabre `/dev/input/event*` e descarta toques acumulados durante a leitura no KOReader, eliminando cliques fantasmas ao fechar livros.
    * **Grade `3×3` (títulos em 2 linhas legíveis `24 px`) ↔ Lista sem ícones (`36 px`),** predefinições de brilho `0%/15%/50%/100%`, toque longo na capa, relógio `HH:MM`, Auto-Dim dinâmico, auto-repouso de 5 min na senha e escape permanente para a interface Amazon.
  * **`rust/busca_ui.rs`:** Pesquisa incremental de livros com teclado QWERTY nativo — exige mínimo de **3 letras** (normalizando acentos `pt-BR`), exibe resultados clicáveis em tempo real e permite abrir o livro direto ou filtrar a Biblioteca.
  * **`rust/config_ui.rs`:** Painel **Configurações** organizado em **2 páginas (`13` cartões exclusivos — 1 função por cartão, zero mistura esquerda/direita)**, incluindo **Modo Escuro** (toggle exclusivo), **Perfil de Desempenho** (*Ultra Econômico* `396 MHz powersave` / *Balanceado* `396↔996 MHz ondemand` / *Ultrarrápido* `996 MHz performance`), Visualização (`Grade 3×3 / Lista`), Ordenação, Tempo de Tela, Controle Remoto (toggle exclusivo), Atualizar Biblioteca, Senha, Destaques/Clippings, Sobre o Dispositivo, Suspender, Reiniciar e Voltar Amazon.
  * **`rust/wifi_ui.rs`:** Gerenciador Wi-Fi nativo (`wpa_cli` + Modo Avião + chave `ON/OFF`) com **Teclado Virtual QWERTY** Aero arredondado em `/dev/fb0` (*waveform* `DU` ~120 ms).
  * **`rust/bloqueio_ui.rs`:** Tela de Bloqueio Aero com teclado 3×4 centralizado, validação contra hash local do Kindle (zero senha hardcoded), botão **`Alt.Senha`** e opção **`Formatar`** com confirmação dupla (`0000` → nova senha obrigatória).

### Passo 4 — Persistência Segura no Boot (Boot Guard 60 s)
Instale o job Upstart em `/etc/upstart/kindle_otimizacao_guard.conf` (remontando `/` como `rw` apenas durante a escrita e devolvendo imediatamente para `ro`):
```conf
description "Supervisor Nativo Rust + Boot Guard 60s (Kindle PW4)"
start on started lab126_gui
task
script
    sleep 8
    if [ -x /var/local/kindle-controle/bin/kindle-optd ]; then
        exec /var/local/kindle-controle/bin/kindle-optd supervisor
    fi
end script
```
> **Modo Seguro Instantâneo:** Se criar um arquivo vazio `MODO_SEGURO` na raiz USB do Kindle e reiniciar, o supervisor ignora todas as otimizações automaticamente.

### Passo 5 — Calibração do KOReader (`SIGSTOP`/`SIGCONT` Seguro)
No `koreader.sh`:
1. Remova serviços de telemetria/OTA/loja de `TOGGLED_SERVICES` (mantenha apenas `webreader kfxreader kfxview`) para que o KOReader **não religue** o bloat ao fechar.
2. Antes de iniciar `./reader.lua`, envie `killall -STOP cvm KPPMainApp` com `trap 'killall -CONT KPPMainApp cvm' INT TERM EXIT` — isso zera CPU/wakeups da interface da Amazon durante a leitura **sem derrubar** `powerd`, `lipcd`, `rex_hall` (capa magnética) nem `Xorg`.
3. Use `scripts/settings.reader.lua` (desativa 16 plugins ociosos, limita cache MuPDF a `16 MB`, ativa *page-ahead*, Wi-Fi auto-off e `save_document = "always"` para sempre gravar a última página lida) e `scripts/defaults.persistent.lua` (desativa recorte automático `DKOPTREADER_CONFIG_TRIM_PAGE = 0` e modo rolagem `DKOPTREADER_CONFIG_PAGE_SCROLL = 0`, garantindo página inteira sem cortes em PDFs e margens seguras em EPUB/MOBI).

### Passo 6 — Aferição Científica de *Deep Sleep* 8 h (`scripts/medir_deepsleep_8h.sh`)
```sh
sh medir_deepsleep_8h.sh iniciar    # antes de 8 h em Modo Avião + capa fechada
sh medir_deepsleep_8h.sh finalizar  # mede % Deep Sleep, mA reais e saúde química Li-Po
```

---

## 🔬 Technical Architecture & Step-by-Step Guide (`en-US`)

### Target Hardware & Physical Limits
* **SoC:** NXP `i.MX6SLL` (single-core ARMv7 Cortex-A9, `vfpv3/vfpd32/neon`, **no hardware integer division `sdiv`/`udiv`**).
* **CPU OPPs:** Only `396 MHz` and `996 MHz` exist in stock DTB.
* **Memory & Storage:** `512 MB LPDDR3` (`128 MB` `/dev/zram0` enabled natively), internal eMMC at `/dev/mmcblk1`, `rootfs` mounted `ro`, `/var/local` mounted with `barrier=1,data=ordered`.
* **Security Boundary:** **HABv4 Secure Boot** is fused (`OCOTP SEC_CONFIG` closed). Never flash unsigned `u-boot`/`uImage` or touch `mmcblk1boot0/1`. All optimizations here run strictly in **post-boot userspace**.

### Why Stock PW4 Feels Slow & Drains Battery
1. **Heavy UI stack on 1 core:** Amazon's `cvm` (Java, ~113 MB) + `KPPMainApp` (React Native, ~61 MB) + `pillow` (WebKit) + `Xorg`/`awesome` consume `~220 MB` RAM.
2. **26+ background daemons:** Telemetry, store, Bluetooth/audio, OTA, and periodic logging jobs wake the single core continuously.
3. **Wi-Fi SDIO (`mmc0:0001:2`):** Audited at **`95,087` wakeups** in `/sys/kernel/debug/wakeup_sources`, preventing deep sleep when Wi-Fi is left on.
4. **RGB-heavy PDFs & software division (`__aeabi_uidiv`):** Converting thousands of RGB images on a single Cortex-A9 core and calling software division per pixel severely bottlenecks page turns.

### Implementation Steps (`en-US`)
0. **Full Access & Environment Setup (Engineering Session Summary):**
   * **B1 Backup (USB):** Full `SHA-256` verified copy of `211/211` files (`304.46 MiB`) + FAT32 header before any changes.
   * **Root Access (`uid=0`) on FW `5.18.1.1.1`:** Enabled by the device owner using public community Kindle modding tools for `5.18.x` (see [Kindle Modding Wiki](https://kindlemodding.org/) — no exploit code is hosted here), followed immediately by cleanup of temporary disk-fill artifacts and creation of the anti-OTA blocker (`/mnt/us/update.bin.tmp.partial`).
   * **B2 Backup (Raw Internal eMMC):** Full raw dump of all `11/11` internal eMMC partitions (`/dev/mmcblk1boot0/1`, `p1`..`p9`, `1.12 GB`) with `11/11` `SHA-256` checksums verified.
   * **On-Demand Inert Remote Control (`kindle-remoted` / `KRPC v1`):** Static ARMv7 Rust admin daemon (`0% CPU / 0 B RAM` when off), launched only on demand via a Library scriptlet, authenticated with a local 32-byte `HMAC-SHA256` pairing key, and immediately terminated via `StopDaemon` after every session.
   * **Key Hardware Findings:** Internal eMMC is `/dev/mmcblk1`; `128 MB` `/dev/zram0` is natively enabled on FW `5.18.1.1.1`; `ondemand` sysfs lives at `/sys/devices/system/cpu/cpufreq/ondemand/`; stock DTB exposes only `396 MHz` and `996 MHz`.
1. **Full `SHA-256` Backups (Mandatory):** Back up the entire USB partition (B1) and raw eMMC partitions `mmcblk1boot0/1`, `p1`..`p9` (B2) with verified `SHA-256` manifests.
2. **E-Ink PDF Optimization:** Run `scripts/otimizar_pdfs_eink.py` to convert embedded RGB images to native E-Ink Grayscale (`<= 1072×1448`) while preserving vector text, TOC, and page integrity.
3. **Static Rust ARMv7 + NEON Compilation (`Kindle Rust OS` Aero Edition — 5-Layer Architecture, see [ARQUITETURA.md](ARQUITETURA.md)):** Cross-compile the full modular native suite (`rust/supervisor.rs`, `rust/hardware_pw4.rs`, `rust/epdc_fb.rs`, `rust/kindle_kernels.rs`, `rust/indexador_rapido.rs`, `rust/ui_moderna.rs`, `rust/capas_kcov.rs`, `rust/shell_fb.rs`, `rust/main.rs`, `rust/lib.rs`, `rust/busca_ui.rs`, `rust/biblioteca_ext.rs`, `rust/config_ui.rs`, `rust/wifi_ui.rs`, `rust/bloqueio_ui.rs`, `rust/documento.rs` — `692.3 KiB` single static binary, `2.75 MB` `VmRSS`, 1 thread, `21/21` unit tests passing with 0 warnings, `flock` single-instance lock, integer-only Aero/Bayer 4×4 Q16 renderer at **`4.03 ms` (`ondemand`) / `7.08 ms` (`396 MHz`)**, **2-page Settings with 1 dedicated card per feature** including **3 persistent performance profiles** — *Ultra Economic* `396 MHz powersave` + 60s Auto-Dim, *Balanced* calibrated `396↔996 MHz ondemand` + 2m Auto-Dim, and *Ultra-Fast* `996 MHz performance` — high-legibility 36 px footer/list typography, instant **3×3 Cover Grid ↔ Icon-Free List** toggle, incremental **3+ character Book Search** with `pt-BR` accent folding, exclusive boot selector via `scripts/modo_ultra_rapido.sh` running `stop lab126_gui` + `stop x` + stopping `phd`/`tmd` via Upstart for **`398.2 MB` / `81.2%` free RAM**, native PW4 `PM_SUSPEND_MEM` + `/proc/touch` `lock`/`unlock` hardware touch resume with orphan `(KEY_POWER, 0)` filtering + `2 s` monotonic `Instant` guard, post-KOReader `evdev` ring-buffer flush preventing ghost reopening loops, `DataEnv` upload-date sorting, automatic last-page persistence & restore, native Wi-Fi + QWERTY keyboard, lockscreen + safe wipe, Dark Mode NEON, and permanent Amazon UI escape hatch) targeting `armv7-unknown-linux-musleabihf` with `-C target-cpu=cortex-a9 -C target-feature=+crt-static,+neon,+vfp3,+d32`.
4. **Boot Guard (`60 s` Dead Man's Switch):** Register `/etc/upstart/kindle_otimizacao_guard.conf` calling the Rust supervisor (`0.780 s` runtime, direct `mount(2)` `MS_NOATIME`, 26 daemons paused, vital services preserved, USB `MODO_SEGURO` escape hatch), immediately remounting `/` back to `ro`.
5. **KOReader `SIGSTOP`/`SIGCONT` & Full-Page Anti-Crop Calibration:** Pause `cvm`/`KPPMainApp` during reading, prevent `koreader.sh` from restarting disabled bloat services on exit, and apply `scripts/settings.reader.lua` (`save_document = "always"`) + `scripts/defaults.persistent.lua` (`DKOPTREADER_CONFIG_TRIM_PAGE = 0`, `DKOPTREADER_CONFIG_PAGE_SCROLL = 0`, full-page fit without clipped borders).
6. **Zero-Observer-Effect 8h Deep Sleep Test:** Use `scripts/medir_deepsleep_8h.sh` to measure `CLOCK_BOOTTIME - CLOCK_MONOTONIC`, true standby mA, and Li-Po chemical health (`charge_full / charge_full_design`).

---

## ⚖️ Avaliação Sincera (Ganhos vs. Perdas) | Honest Engineering Assessment

### 🇧🇷 Em Português
* **O que você ganha de verdade:** Quase metade do consumo em repouso ativo (`-44,9%`), bateria durando semanas em Modo Avião, PDFs pesados muito mais leves no KOReader, `+20,56 MB` de RAM livre e boot/indexação em milissegundos em Rust.
* **O que você abre mão:** Loja Kindle, Whispersync/nuvem, Bluetooth/Audible e atualizações OTA ficam pausados (tudo 100% reversível; livros entram via USB).
* **Limite físico real:** O PW4 (2018) continua sendo um **single-core Cortex-A9 de 996 MHz com tela Carta 1000 (`120–350 ms`)**. Na interface nativa da Amazon ele fica mais estável, mas nunca terá a instantaneidade de um Paperwhite 11/12 dual-core. Chegamos muito perto do **teto físico seguro** deste hardware.

### 🇺🇸 In English
* **Real-world gains:** `-44.9%` active-idle power draw, multi-week standby in Airplane Mode, dramatically smoother heavy PDFs in KOReader, `+20.56 MB` free RAM, and millisecond-class Rust boot/indexing.
* **Trade-offs:** Amazon Store, Whispersync/cloud sync, Bluetooth/Audible, and OTA updates are paused/blocked (fully reversible; sideload books via USB).
* **Hardware ceiling:** The 2018 PW4 is still a **single-core 996 MHz Cortex-A9 with a Carta 1000 panel (`120–350 ms` physical ink latency)**. This project reaches the practical safe ceiling of this hardware without risking bricking.

---

## 📄 Licença | License
Distribuído sob a licença **MIT** ([LICENSE](LICENSE)). Use por sua conta e risco e sempre faça backups completos com verificação `SHA-256` antes de modificar qualquer dispositivo.
