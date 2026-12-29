# Relatório de como ter acesso total ao Kindle — manual cirúrgico para outro modelo de IA

> **Destinatário:** modelo de IA/agente de código (com terminal PowerShell, leitura/escrita de arquivos, rede e capacidade de pedir uma única ação física ao operador quando inevitável). Este documento ensina **exatamente** o que foi feito, em que ordem, com quais ferramentas, comandos, códigos, links e critérios de validação.  
> **Aparelho-alvo deste relato:** Kindle Paperwhite 4, 10ª geração (`PQ94WIF`), 8 GB · serial `<SERIAL>` (anonimizado) · firmware `5.18.1.1.1 (476968 023)` · kernel Linux `4.1.15-lab126` · i.MX6 SoloLite ARMv7 Cortex-A9 1 núcleo · 512 MB RAM (`MemTotal: 502340 kB`) · eMMC `mmcblk1` 7.456 MiB.  
> **Data da execução original:** dezembro/2026, em Windows 10 x64 + PowerShell 5.1 (ambiente local do operador; dados de máquina omitidos).  
> **Resultado obtido:** root ativo via SpiderCat (`jb.sh v2.7.0`), Controle a Distância KRPC (próprio do plano) implantado e validado, backups B1+B2 selados por SHA-256, tuning de kernel/energia reversível aplicado, relatório A/B %, testes aprovados e daemon parado de forma limpa.  
> **Atualização (Parte II — Seções 20 a 26):** incorporadas, sem remoção de nenhum dado original, todas as descobertas reais pós-acesso no hardware Paperwhite 4 — exclusividade `stop lab126_gui + stop x`, suspensão `PM_SUSPEND_MEM` com `/proc/touch` (`goodix-ts`), proteção contra *ghost re-suspend* e loop `evdev` pós-KOReader, diagnóstico forense de bateria com 3 perfis `cpufreq`, arquitetura modular em 5 camadas e motor gráfico Aero E-Ink (`Q16`).

---

## Sumário Estruturado

- **Parte I — Acesso Total, Jailbreak, Backups Forenses e Tuning Base (Seções 0 a 19):** contrato de execução, placeholders, gates G0–G10, USB, B1/B1b, SpiderCat, cross-compile ARMv7 musl, deploy fora de `noexec`, KRPC TCP/HMAC, dump B2 das 11 partições eMMC, baseline/tuning A/B, mapa de arquivos, armadilhas iniciais e critérios de aceitação.
- **Parte II — Evolução Pós-Acesso Total: Kindle Rust OS, Kernel e Energia (Seções 20 a 26):**
  - [Seção 20](#20-exclusividade-real-de-interface-stop-lab126_gui--stop-x-e-escape-seguro) — Exclusividade real de UI (`stop x`), boot seletivo, `flock` e `setsid` no KRPC.
  - [Seção 21](#21-suspensao-profunda-pm_suspend_mem-driver-goodix-ts-proctouch-e-botao-power) — Suspensão profunda, `/proc/touch`, desduplicação `KEY_POWER` e PIN/reset.
  - [Seção 22](#22-diagnostico-forense-de-bateria-e-3-perfis-selecionaveis-cpufreq--upstart--wi-fi) — Causas de dreno, parada Upstart, rádio Wi-Fi e perfis de desempenho.
  - [Seção 23](#23-integracao-koreader-sem-corte-de-pagina-ultima-pagina-e-dreno-evdev-pos-leitura) — PDFs sem corte, persistência de página e correção do loop pós-KOReader.
  - [Seção 24](#24-arquitetura-modular-em-5-camadas-motor-aero-e-ink-q16-e-evolucao-de-ux) — 5 camadas, motor `Q16`, benchmark `4,03 ms` / `2,75 MB`, Configurações em 2 páginas, Lista e Busca.
  - [Seção 25](#25-armadilhas-adicionais-pos-acesso-complemento-a-secao-18) — Novas armadilhas reais encontradas e suas correções exatas.
  - [Seção 26](#26-criterios-de-aceitacao-estendidos-complemento-a-secao-19) — Checklist complementar para validação completa do Kindle Rust OS.

---

## 0. Contrato de execução para o modelo de IA (leia antes de rodar qualquer comando)

### 0.1 Placeholders — troque pelos valores reais do seu ambiente (sem publicá-los)

| Placeholder | Significado | Como obter |
|---|---|---|
| `<SERIAL>` | Serial de 16 caracteres do Kindle | `Get-PnpDevice` (seção 4) ou pasta `system`/backup; nunca hardcode em relatório público |
| `<FW>` | Versão de firmware | `Get-Content "<DRIVE>:\system\version.txt"` |
| `<DRIVE>` | Letra do USB do Kindle no Windows (ex.: `E`) | `Get-CimInstance Win32_LogicalDisk` |
| `<HOME>` | Perfil do usuário Windows (`%USERPROFILE%`) | `$env:USERPROFILE` |
| `<WORKSPACE>` | Raiz local dos projetos (ex.: pasta `Kindle`) | escolha sua; mantenha a mesma estrutura de subpastas |
| `<BACKUP>` | Pasta de backup forense (ex.: `<UNIDADE_BACKUP>:\Kindle Backup\sessao_<SERIAL>_<FW>`) | criada por você na seção 5 |
| `<IP_KINDLE>` | IP do Kindle na LAN | descoberto por varredura na seção 12 |
| `<IP_PC>` | IP do PC na LAN | `ipconfig` |
| `<REDE1>/24`, `<REDE2>/24` | Redes locais a varrer | `ipconfig` (evite faixas públicas) |
| `<CHAVE_PAREAMENTO>` | Segredo de 32 bytes do KRPC | gerado por script (seção 10); **nunca** imprimir nem versionar |

**Regra de sigilo:** nos relatórios/logs que você gerar, mantenha serial, IPs, nomes de usuário, nome do chat, IDs de sessão/automação, impressão digital da chave e nomes de documentos pessoais como placeholders. O valor real só circula na memória e nos arquivos de configuração do aparelho.

### 0.2 Regras invioláveis (o não cumprimento invalida o processo)

1. **Nada é escrito no Kindle antes de B1 + B1b estarem íntegros** (seção 5).
2. **Nada de tuning é aplicado antes do dump B2 das partições estar re-hashado e selado** (seção 13).
3. **Nunca exiba a chave de pareamento** em saída de terminal, relatório ou log.
4. **Não faça perguntas ao operador** a menos que exista uma etapa física inevitável (tocar na tela do Kindle). Fora isso, execute sozinho, registre e siga.
5. **Toda alteração interna é volátil e reversível**: guarde snapshot LIFO antes de aplicar; nunca remova o caminho de reversão.
6. **Ao final**: gere relatório, rode testes, pare o daemon com `StopDaemon`, confirme porta 19443 fechada. Só desligue o PC se o operador tiver ordenado explicitamente, e como **último comando absoluto**.
7. **Não deixe o Kindle suspender/dormir** durante o processo (reafirme `SetIdleTimeout` em cada sessão; Wi-Fi ligado).

### 0.3 Gates obrigatórios (só avance se o critério de saída passar)

| Gate | Fase | Critério objetivo de aprovação |
|---|---|---|
| G0 | Reconhecimento USB | `version.txt` lido; serial confere no PnP; inventário salvo |
| G1 | Backup B1 | 211/211 arquivos conferem por SHA-256; `SELO_INTEGRIDADE_B1.json` = `APROVADO_100_PORCENTO_SHA256` |
| G2 | Snapshot B1b | cópia integral atual com manifesto próprio; 0 erros |
| G3 | Jailbreak | `privesc_marker.txt` com `uid=0 euid=0`; `documents\JAILBROKEN.txt`; `jb.sh v2.7.0` |
| G4 | Binários ARMv7 | ELF32, `EM_ARM (40)`, **sem** `PT_INTERP`/`PT_DYNAMIC`; hashes PC×Kindle idênticos |
| G5 | Daemon KRPC | `PingStatus` responde `OkStatus`; porta 19443 aberta; `SetIdleTimeout` aplicado |
| G6 | Backup B2 | 11/11 dumps com SHA-256 local = hash do stream; `SELO_INTEGRIDADE_B2.json` |
| G7 | Tuning + A/B | baseline e pós-tuning medidos; nenhuma regressão relevante; reversão testada/documentada |
| G8 | Testes | `cargo test` 0 falhas + `kindle-host --headless --auto-teste` exit 0 |
| G9 | Encerramento | `StopDaemon` → `DaemonStopping`; porta 19443 fechada (`connect_ex != 0`) |
| G10 | Relatório + fim | relatório em 2 cópias; automação pausada; só então desligar o PC (se ordenado) |

### 0.4 Registro de evidências

Grave cada saída relevante em arquivos (nunca só na conversa): `<WORKSPACE>\jailbreak-spidercat\relatorios\krpc_*.json`, `...\checagens.log`, `...\ESTADO_PROCESSO.md`, cópias em `<BACKUP>\relatorios\`. Use UTF-8 (`pt-BR`) e timestamps `dd/mm/aaaa HH:MM:SS`.

---

## 1. Resumo executivo (o que é “acesso total” aqui)

| Camada | Acesso obtido | Prova verificável |
|---|---|---|
| USB básico (estoque) | Ler/escrever apenas a pasta do usuário (`/mnt/us` ↔ `<DRIVE>:\`) | Inventário FAT32; nenhum comando Linux interno |
| Jailbreak (SpiderCat, `jb.sh v2.7.0`) | Código arbitrário como root (`uid=0`) via scriptlets/KPM | `<DRIVE>:\privesc_marker.txt` (`jb.so constructor: uid=0 euid=0`); `<DRIVE>:\documents\JAILBROKEN.txt` |
| Controle a Distância (KRPC do plano) | Binários/shell root sob demanda em TCP autenticado por HMAC (porta 19443); 0% de CPU parado | `PingStatus` `OkStatus`; `StopDaemon` → porta fechada |
| Tuning interno | `sysfs/procfs`, escalonador de bloco, remontagem, prioridades, carga (BD71827) | `kindle-optd status`: `deadline`, `perfil_ativo=true`, Input Boost ativo |

**Limites honestos (não esconda do operador):**

1. O tuning de kernel é **volátil**: some no reboot e é reversível a qualquer momento.
2. O benchmark de armazenamento (arquivo temporário, cache quente, ~3 s) ficou **estatisticamente plano (~0–1%, ruído)**. O ganho esperado é de **latência sob toque/carga** (prioridade de leitura da UI, isolamento do indexador, governor mais responsivo), não de vazão bruta.
3. `kindle-reader-fb` foi **implantado, mas não executado remotamente** (é interativo/tela-cheia; rodar sem o operador presente tomaria a tela).
4. KOReader/Jobman via KPM é opcional e **não** foi instalado (exigiria digitar `;kpm ...` na barra de pesquisa do aparelho).

---

## 2. Ambiente, ferramentas, MCPs, skills, bibliotecas e links

### 2.1 Shell e toolchain (Windows 10 + PowerShell 5.1)

```powershell
# Prefixar o PATH em cada sessão nova (cargo/rustc e MinGW não ficam no PATH global)
$env:Path = "<HOME>\.tools\mingw64\bin;<HOME>\.cargo\bin;$env:Path"
cargo --version                     # cargo 1.101.0 (6b5fa4792 2026-12-16)
rustup target list --installed      # armv7-unknown-linux-musleabihf | x86_64-pc-windows-gnu | x86_64-pc-windows-msvc
curl.exe -L --fail --retry 3 -o spidercat.azw3 https://kindlemodding.org/spidercat/spidercat.azw3
```

- **Rust:** compilador em `<HOME>\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin\cargo.exe`; linker ARM `rust-lld` embutido. Alvo ARM: `armv7-unknown-linux-musleabihf`. **Não** tente MSVC (ausente) nem reinstalar rustup/MinGW.
- **Python:** `python` do PATH, com **apenas biblioteca padrão** (`hashlib, hmac, socket, struct, json, pathlib, subprocess, shutil, secrets, concurrent.futures, ipaddress, time, tempfile`). Zero `pip install`.
- **Ferramentas do agente usadas:** leitura/escrita/edição de arquivos, busca (grep/glob), shell, requisição web e **automação agendada** (checagem periódica a cada 10 min durante a execução; pausada ao final).
- **Skills:** nenhuma skill especializada foi necessária; a pesquisa oficial foi feita por busca/fetch web. Se você tiver uma skill de navegador/disco, pode usá-la apenas para a pesquisa das páginas oficiais.
- **MCPs:** (a) MCP próprio do plano `kindle-host.exe mcp` (stdio JSON-RPC) com ferramentas `kindle_sincronizar_contexto`, `kindle_atualizar_etapa_projeto`, `kindle_executar_backup_b1`, `kindle_executar_comando_root`, `kindle_desativar_controle_remoto`. **Bugs reais observados:** `tools/call` falhava com `stream did not contain valid UTF-8` em execuções root (initialize/tools-list funcionavam) → contorne usando o cliente KRPC Python direto (seção 12), que espelha `wire.rs`/`auth.rs`. (b) MCP de visão local estava disponível, mas não foi necessário (nenhuma imagem na tarefa).

### 2.2 Bibliotecas Rust usadas nos crates do plano

`serde`/`serde_json`, `sha2`, `hmac`, `subtle`, `hex`, `lz4_flex` (compactação opcional de dump), `libc` (daemon/optd ARM). No host Windows: `windows-sys 0.59` (Win32/GDI/HiDPI/IO/Security/Threading), `getrandom 0.2`, `rayon 1.10`, `lopdf 0.34` (feature `nom_parser`), `flate2` (`rust_backend`), `zune-jpeg 0.4`, `jpeg-encoder 0.6`.

### 2.3 Links oficiais (públicos)

| Recurso | URL exata |
|---|---|
| Wizard (método por serial+FW) | `https://kindlemodding.org/jailbreak-wizard.html` |
| Mapa JSON do wizard | `https://raw.githubusercontent.com/KindleModding/kindlemodding.github.io/main/static/jailbreaks.json` |
| Guia SpiderCat (método escolhido) | `https://kindlemodding.org/jailbreaking/SpiderCat/` |
| Download direto SpiderCat | `https://kindlemodding.org/spidercat/spidercat.azw3` |
| Alternativas para PW4 | `https://kindlemodding.org/jailbreaking/Sanctuary/` · `.../SpringBreak/` · `.../AdBreak/` |
| Anti-OTA (encher disco) | `https://kindlemodding.org/jailbreaking/prevent-auto-update/` |
| Pós-jailbreak (scriptlets/KPM) | `https://kindlemodding.org/jailbreaking/whats-next/` · `.../installing-homebrew.html` |
| Jobman (SSH/bateria, opcional) | `https://kindlemodding.org/jailbreaking/whats-next/jailbreaking-manager/` · `https://github.com/KindleTweaks/Jobman` |
| KOReader via KPM (opcional) | `https://kindlemodding.org/jailbreaking/whats-next/getting-koreader/` (`;kpm install koreader`) |

---

## 3. O que o chat Antigravity já tinha feito (histórico sanitizado)

Chat **“Kindle 10 Performance Issues And Slowness”** (ID `<CHAT_ID>`, ~400 passos, dezembro/2026, modelo Gemini Neon High):

1. **Diagnóstico (passos 0–29):** causas da lentidão — single-core + 512 MB contra UI pesada (Java/CVM + WebKit/Mesquite + React Native), indexador, eMMC/`cc.db`, controlador E-Ink EPDC, telemetria/Wi-Fi, vazamentos após uptime longo.
2. **Plano mestre (passo 71) + 5 subagentes (passo 55):** energia, performance, software, confiabilidade e kernel (IDs `<SUBAGENTE_ENERGIA>`, `<SUBAGENTE_PERF>`, `<SUBAGENTE_SW>`, `<SUBAGENTE_CONFIAB>`, `<SUBAGENTE_KERNEL>`). Entregou 9 fases: B1/B2, KRPC inerte, baseline A/B, ativos, kernel/energia, reader-fb, host GUI/MCP, performance, confiabilidade, relatório %.
3. **Implementação v1 (passos 75–326):** 7 crates (`kindle-proto`, `kindle-kernels`, `kindle-remoted`, `kindle-optd`, `kindle-bench`, `kindle-reader-fb`, `kindle-host`), extensão KUAL, MCP, binários ARMv7. Dificuldades reais resolvidas: cross-linker GNU/gnullvm (scripts em `.cargo\gnullvm_linker.py`), UI `egui` → Win32 nativa, guarda de magic SQLite antes de `VACUUM`. Fechou com backup B1 (211/211) e 5 PDFs otimizados via USB.
4. **KUAL (passos 327–344):** o operador copiou arquivos, mas **não conseguiu abrir o KUAL nem executar Sanctuary/SpringBreak** → continuou sem root.
5. **Limpeza v2 “só USB” (passos 345–380):** removeu do Kindle (`extensions/`, `mrpackages/`) e do workspace (`remoted/optd/bench/reader-fb/proto`, MCP), deixando um projeto enxuto só com `kindle-kernels`+`kindle-host`. Otimizou 13/22 PDFs (270 imagens para 4 bits) e isolou 8 EPUBs com `.noindex`; o relatório mediu no PC (não no sistema interno): biblioteca −10,2%, latência USB −54,5%.
6. **Fecho (passos 381–386):** o operador relatou “continua muito lento”; o Antigravity atribuiu à reindexação pós-USB e **recusou executar root/jailbreak**. Nada mais foi feito no chat.

**Decisão da reexecução:** reconstruir a v1 fiel ao plano (seção 8) e usar o stack oficial atual apenas onde o plano ficou obsoleto — **KUAL → scriptlets** (a wiki informa que KUAL não funciona no stack `hdnext`).

---

## 4. Passo 1 — Acesso básico via USB (somente leitura primeiro)

```powershell
Get-CimInstance Win32_LogicalDisk | Where-Object DeviceID -eq '<DRIVE>:'
# esperado: VolumeName=Kindle, FAT32, ~6,69 GB
Get-PnpDevice -PresentOnly | Where-Object FriendlyName -match 'Kindle'
# confirma o serial no caminho USBSTOR\DISK&VEN_KINDLE&PROD_INTERNAL_STORAGE&REV_0401\<SERIAL>&0
Get-Content '<DRIVE>:\system\version.txt'   # Kindle 5.18.1.1.1 (476968 023)
```

Inventário medido no caso original: 212 arquivos / 313.442.478 B (incluindo `System Volume Information`), 22 PDFs, 8 `.epub` já em subpasta `.noindex`, 8 bancos SQLite visíveis na raiz (`Index.db`, `vocab.db` etc. — `cc.db` interno só aparece com root), `\system\pdf` com 33 caches antigos (6.592.022 B).

**Regra:** não altere nada em `<DRIVE>:\` antes dos backups da seção 5.

---

## 5. Passo 2 — Backups forenses OBRIGATÓRIOS antes de tocar em nada

**B1 (já existia, foi reverificado):** espelho `<BACKUP>\fase_b1_usb\espelho_e\` + `manifesto_sha256.json` + `SELO_INTEGRIDADE_B1.json` — 211 arquivos, 319.250.621 B, selo `APROVADO_100_PORCENTO_SHA256`. A reverificação em Python (`scripts\etapa0_backup.py`) conferiu o SHA-256 de cada arquivo do manifesto: **211 conferem, 0 divergências**. (Bug real do conferidor: `path.lstrip("./")` removia o ponto inicial de `.active_content_sandbox` e gerava 3 falsos “ausentes”; use `removeprefix("./")` ou `Path` relativo correto.)

**B1b (novo snapshot pré-jailbreak):** o mesmo script copiou o `<DRIVE>:\` atual para `<BACKUP>\fase_b1b_pos_otimizacao_<AAAAMMDD>\` — 210 arquivos / 313.442.390 B, 0 erros, com `manifesto_sha256_snapshot.json`. Restaurador de emergência gerado: `<PASTA_BACKUP_RAIZ>\Restaurar_Kindle_Emergencia.bat`.

```powershell
python "<WORKSPACE>\jailbreak-spidercat\scripts\etapa0_backup.py"
# == A) VERIFICACAO DO BACKUP B1 ==  conferidos=208+3 divergencias=0
# == B) SNAPSHOT DO ESTADO ATUAL ==  copiados=210 ... SNAPSHOT_OK = True
```

**Como implementar o script (se for recriar):** copie a árvore USB preservando estrutura para `fase_b1b_*`; para cada arquivo calcule SHA-256 em blocos de 1 MiB, grave tamanho/mtime/hash no manifesto JSON; escreva manifesto via `.tmp` + `flush` + `os.replace` (escrita atômica). No selo B1, valide todos os arquivos do manifesto e grave o JSON de selo com status apenas se `divergencias == 0`.

---

## 6. Passo 3 — Escolher o método de jailbreak certo (pesquisa oficial)

Do `jailbreaks.json` do wizard, para **PW4**:

| Método | Faixa de firmware |
|---|---|
| SpiderCat | 5.16.3 – 5.19.5 (escolhido) |
| Sanctuary | 5.16.4 – 5.18.3 |
| SpringBreak | 5.18.1 – 5.18.1.1.1 (máximo exato) |
| AdBreak | até 5.18.1 |
| WinterBreak | < 5.18.1 |

**Escolha e por quê:** SpiderCat — primeiro do wizard, faixa mais larga, sideload por USB de um único `.azw3`. Evita “encher com pastas aninhadas” (SpringBreak) e varredura de portas de 20 min com digitação de ID (Sanctuary).

---

## 7. Passo 4 — Staging do SpiderCat + anti-OTA (tudo pelo PC)

```powershell
curl.exe -L --fail --retry 3 -o "<WORKSPACE>\jailbreak-spidercat\pacote\spidercat.azw3" "https://kindlemodding.org/spidercat/spidercat.azw3"
# conferir: 484.178 bytes · SHA-256 público do arquivo oficial: 3e2e39221cae9e44385d4069aa57a1d5e539b176f831f24e740b158daa72294b
# header PalmDOC esperado: b'SpiderCat\x00...'  ->  copiar para <DRIVE>:\documents\spidercat.azw3 (hash idêntico)
```

**Anti-OTA** (`scripts\preencher_anti_ota.py`): grava `<DRIVE>:\fill_disk\fill_NNN.bin` de **256 MiB** cada com `flush` + `os.fsync`, até restarem **80 MiB livres** (faixa alvo 50–110 MB). No caso original: 24 arquivos, 6.294.036.480 B. Verifique que **não** existe `update*.bin` na raiz da unidade antes/depois. O objetivo é impedir que o aparelho baixe um update de firmware no meio do processo.

**Única etapa manual (na tela do Kindle — peça ao operador quando chegar aqui):**

1. ejetar com segurança o USB no PC;
2. ligar o **Wi-Fi** (Modo Avião desligado);
3. abrir Biblioteca → tocar no livro **SpiderCat**;
4. aguardar a sequência (tela branca → texto → “Restarting Kindle” / reboot);
5. reconectar o USB e voltar ao PC.

**Verificação do jailbreak (pelo USB):**

```text
<DRIVE>:\privesc_marker.txt        -> jb.so constructor: uid=0 euid=0 pid=<PID>
<DRIVE>:\documents\JAILBROKEN.txt  -> You are jailbroken! (jb.sh v2.7.0) / SpiderCat Jailbreak by sparklerfish
<DRIVE>:\libkh\  (stack hdnext presente) · version.txt continua 5.18.1.1.1
```

Com isso o aparelho está com **root interno** (`uid=0`) e o jailbreak persiste no armazenamento. Gate G3 aprovado.

---

## 8. Passo 5 — Reconstrução fiel do programa do plano (o código apagado na limpeza v2)

A v1 tinha sido removida do workspace no passo 345 do chat original. Ela foi **reconstruída dos registros** por `scripts\reconstruir_plano_original.py`, que:

1. lê os logs JSONL do chat principal e dos 5 subagentes em `<HOME>\.gemini\antigravity\brain\<ID>\.system_generated\logs\` (`transcript_full.jsonl`);
2. aplica cronologicamente todos os `write_file`/`edit_file` (caminhos remapeados para `<WORKSPACE>\plano-original\`) **com corte em um timestamp UTC imediatamente anterior à limpeza v2** (no caso, 2026-12-24T18:29:00Z);
3. resultado: **90 writes + 22 edits, 0 falhas, 83 arquivos**.

Estrutura de crates reconstruída (todos os 7 crates do plano):

| Crate | Função (fiel ao plano) |
|---|---|
| `kindle-proto` | Protocolo KRPC v1: header 64 B, HMAC-SHA256, anti-replay, structs A/B |
| `kindle-kernels` | Micro-kernels SIMD: Luma8, quantização Carta 4-bit, unsharp, Atkinson |
| `kindle-remoted` | Agente root sob demanda: TCP KRPC 19443, FS atômico, dump de partições, kernel, telemetria, ciclo de vida inerte |
| `kindle-optd` | Tuning volátil LIFO (`kernel_snapshot.rs` ~79,6 KB), Input Boost epoll, energia BD71827 |
| `kindle-bench` | Benchmark A/B M1–M6 (`CLOCK_MONOTONIC_RAW`, sem efeito observador) |
| `kindle-reader-fb` | Leitor direto em framebuffer EPDC (`/dev/fb0`, page-ahead) |
| `kindle-host` | Host Windows: GUI Win32 High-DPI pt-BR (tooltip flutuante > 2000 ms), CLI, MCP stdio, backup B1, otimizador PDF/EPUB/SQLite, sync `.kindle-sync` com lock |

**Regra de ouro:** não invente substitutos para os crates do plano (ex.: trocar o controle a distância por outro app) antes de reconstruir e validar o que o plano pede.

---

## 9. Passo 6 — Compilação cruzada e validação ELF

```powershell
$env:Path = "<HOME>\.tools\mingw64\bin;<HOME>\.cargo\bin;" + $env:Path
$cargo = "<HOME>\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin\cargo.exe"
# .cargo\config.toml do plano: target-dir <TARGET_DIR>; ARM com linker rust-lld, -C target-cpu=cortex-a9, +crt-static, relocation static
& $cargo build --release --target armv7-unknown-linux-musleabihf -p kindle-remoted -p kindle-optd -p kindle-bench -p kindle-reader-fb
& $cargo build --release -p kindle-host
```

Validação ELF obrigatória em Python (`struct` lendo header + program headers): todos devem ser **ELF32, `EM_ARM (40)`, `PT_INTERP=False`, `PT_DYNAMIC=False`** — binários estáticos, sem dependência de glibc. Artefatos em `<WORKSPACE>\plano-original\bin\`:

| Binário | Bytes | SHA-256 (16 primeiros) |
|---|---:|---|
| `kindle-remoted` | 735.364 | `345c2cff0bec44af` |
| `kindle-optd` | 544.676 | `cb72893c1bce094e` |
| `kindle-bench` | 438.076 | `aa249aa06979c847` |
| `kindle-reader-fb` | 385.968 | `e2b3ee1c8a87aa6b` |
| `kindle-host.exe` | 1.248.256 | `d93bcf2d631abb2e` |

(O host Windows também precisa passar `kindle-host.exe --headless --auto-teste` com exit 0.)

---

## 10. Passo 7 — Pacote de implantação, pareamento e cópia via USB

`scripts\montar_pacote.py` monta `<WORKSPACE>\plano-original\pacote-deploy\extensions\controle_distancia\` contendo:

- `bin\` com os 4 binários ARMv7;
- `config.xml`, `menu.json` (extensão estilo KUAL), scripts `ligar.sh`, `desativar.sh`, `status.sh`, `reverter_original.sh`, `boot_guard.sh`;
- gera a **chave de pareamento de 32 bytes** (`secrets.token_bytes(32)`), gravada **idêntica** em `<WORKSPACE>\plano-original\.kindle-sync\pareamento.key` (PC) e `extensions\controle_distancia\pareamento.key` (Kindle).

**Sem a mesma chave dos dois lados o handshake HMAC é rejeitado** (`carregar_chave_pareamento` em `config.rs`). Nunca imprima a chave; se precisar citar, mostre apenas um prefixo de hash, e mesmo assim evite.

```powershell
# Com o jailbreak já ativo e o Kindle montado em <DRIVE>:
Copy-Item "<WORKSPACE>\plano-original\pacote-deploy\extensions\controle_distancia" "<DRIVE>:\extensions\" -Recurse
Copy-Item "<WORKSPACE>\jailbreak-spidercat\para-copiar-apos-jb\*.sh" "<DRIVE>:\documents\"
Remove-Item "<DRIVE>:\fill_disk" -Recurse -Force     # libera o espaço (~6 GiB)
```

**Conferência pós-cópia:** SHA-256 dos 4 binários ARM idênticos entre PC e `<DRIVE>:\extensions\controle_distancia\bin\`; chave de pareamento presente nos dois lados; scriptlets em `<DRIVE>:\documents\` — `lancar_controle_distancia.sh`, `parar_controle_distancia.sh`, `diagnostico_root.sh`, `diagnostico_controle.sh`, `aplicar_kernel_optd.sh`, `reverter_kernel_optd.sh`, `status_energia_optd.sh`, `instalar_e_lancar_controle.sh`, entre outros.

---

## 11. Passo 8 — Lançamento do daemon: falha real (noexec em `/mnt/us`) e correção

**1ª tentativa (sem sucesso):** tocar `lancar_controle_distancia.sh` direto de `/mnt/us` — o daemon não respondeu; varredura de 508 hosts na porta 19443 sem resultado.

**Diagnóstico provado pelo instalador** (`<DRIVE>:\documents\instalacao_controle.log`): o scriptlet roda como root e o `mount` mostra:

- `/mnt/us`: `fuse.fsp (rw,nosuid,nodev,noatime)` → **sem execução de binários**;
- `/var/local`: `ext3 (rw,relatime,barrier=1,data=ordered)` → executável.

**Correção aplicada por `instalar_e_lancar_controle.sh`:**

1. `id` confirma `uid=0`;
2. copia os 4 binários para **`/var/local/kindle-controle/bin/`** com `chmod 755`;
3. executa `kindle-remoted status` → `INERTE` (exit 0);
4. executa `kindle-remoted iniciar` → PID do daemon (ex.: 10435), lock/snapshot criados em `/var/run`.

**Detalhes do daemon (de `kindle-remoted`):** ao iniciar faz `fork+setsid`, redireciona stdio para `/dev/null`, faz bind em `0.0.0.0:19443`, e quando parado fica 100% inerte (0 processos, 0 sockets, 0 timers). Timeouts padrão: 300 s sem handshake, 900 s ocioso (ajustável via `SetIdleTimeout`). Ele **não liga o rádio Wi-Fi sozinho** — no `snapshot_estado.rs` só mexe em `preventScreenSaver`, `usb0` e iptables da porta 19443. **Portanto, lance com o Wi-Fi já ligado.**

**Atualização dos lançadores:** preferir `/var/local/kindle-controle/bin/<binário>` com fallback para `/mnt/us/extensions/controle_distancia/bin/<binário>`.

**Validação:** com o Kindle na mesma rede do PC, faça a varredura da seção 12 e obtenha `PingStatus` `OkStatus`.

---

## 12. Passo 9 — Descoberta na rede e protocolo KRPC (código do acesso)

```powershell
python "<WORKSPACE>\jailbreak-spidercat\scripts\scan_krpc.py" <REDE1>/24 <REDE2>/24
# ABERTO: <IP_KINDLE>  primeiros_bytes=b'KRPC\x01\x00\x01\x00...'  -> daemon em <IP_KINDLE>:19443
```

**Wire (de `kindle-proto\wire.rs`):** header fixo de 64 bytes little-endian:

```
magic[4]="KRPC" | version u16=1 | kind u8 | flags u8 | seq u64 | json_len u32 | bin_len u32 | reserved[8] | hmac_tag[32]
```

Depois do header: `json || binário`. Kinds: `1=Hello, 2=Auth, 3=RpcJson, 4=BinaryChunk, 5=StreamEnd, 255=Abort`.

**Autenticação (de `auth.rs`):**

```
chave_sessao = HMAC-SHA256(chave_mestra, "KRPC-V1-SESSION" || server_nonce || client_nonce || session_id_le64)
tag          = HMAC-SHA256(chave_sessao, header[0..32] || json || bin)
```

Sequência anti-replay estrita: `Hello` (seq 0, sem HMAC) → `Auth` (seq 1, com HMAC) → RPCs (seq 2, 3, …).

**Corpo (de `mensagens.rs`):** requisição JSON `{"metodo": "...", "params": {...}}`, resposta `{"status": "OkExec|OkBenchmark|OkParticoes|OkOperacao|OkStatus|DaemonStopping|Erro", "dados": ...}`. Métodos: `PingStatus`, `SetIdleTimeout{segundos}`, `ExecCommand{programa,argumentos,timeout_ms,remontar_rootfs_rw}`, `ReadFile`, `WriteFileAtomic`, `MovePath`, `RemovePath`, `InventoryPartitions`, `StreamPartitionDump{dispositivo_bloco,comprimir_lz4,offset_bytes,limite_bytes}`, `ApplyKernelProfile{id_perfil,parametros,id_transacao}`, `RollbackKernelProfile`, `RunBenchmark{amostras_io_mb,rodada}`, `StopDaemon`.

**Cliente executável usado:** `scripts\krpc_cliente.py` (Python puro), que lê um JSON de plano com operações `request`, `exec` e `dump_list`, executa em uma sessão e grava os resultados em JSON:

```powershell
python "<WORKSPACE>\jailbreak-spidercat\scripts\krpc_cliente.py" "<IP_KINDLE>:19443" "<WORKSPACE>\jailbreak-spidercat\scripts\plano_fase2.json" "<WORKSPACE>\jailbreak-spidercat\relatorios\krpc_fase2.json"
```

- **Execução sem shell no servidor:** `execve` direto em `exec_seguro.rs`; shell (`/bin/sh -c`) só quando o próprio plano pede explicitamente `programa="/bin/sh"` e `argumentos=["-c","..."]`.
- **Formato do plano (exemplo do `plano_fase2b.json`):** lista de objetos, ex.:
  `{"op":"exec","programa":"/var/local/kindle-controle/bin/kindle-optd","argumentos":["aplicar"],"timeout_ms":120000}`,
  `{"op":"request","req":{"metodo":"RunBenchmark","params":{"amostras_io_mb":8,"rodada":"otimizado_optd"}}}`,
  `{"op":"exec","programa":"/bin/sh","argumentos":["-c","echo SCHED=$(cat /sys/block/mmcblk1/queue/scheduler); ..."],"timeout_ms":30000}`.
- **Cada invocação do cliente é uma sessão nova** (Hello/Auth/RPC): reafirme `SetIdleTimeout` (ex.: 7200 s) em toda sessão longa para não deixar o aparelho dormir/apagar a sessão.

**Diagnóstico root inicial coletado via KRPC:** `/proc/meminfo` (`MemTotal 502340 kB`, `MemAvailable ~214 MB`), `SwapTotal 131068 kB`, `loadavg ~1.08`, scheduler em `[cfq]` (`noop deadline [cfq]`), `swappiness=60`, `vfs_cache_pressure=100`, governador `ondemand`, zram ativo, bateria 80% / 1409 mAh.

---

## 13. Passo 10 — B2: dump raw das partições e selo (antes de qualquer tuning)

Partições reais via `InventoryPartitions` (`mmcblk1`, 7.456 MiB): `p1` 16 MiB (kernel/idme), `p2` 4 MiB (diags), `p3` 2 MiB (`/keys`), `p4/p5` 0,5 MiB cada, `p6` 16 MiB, `p7` 256 MiB, `p8` 512 MiB (`/`), `p9` 256 MiB (`/var/local`), `p10` 6.392 MiB (dados do usuário — **não duplicada**, pois já está espelhada bit a bit no B1 USB), `boot0/boot1` 4 MiB cada.

```powershell
python "<WORKSPACE>\jailbreak-spidercat\scripts\krpc_cliente.py" "<IP_KINDLE>:19443" "<WORKSPACE>\jailbreak-spidercat\scripts\plano_b2.json" "<WORKSPACE>\jailbreak-spidercat\relatorios\krpc_b2.json"
# dump_list com comprimir_lz4=false para boot0, boot1, p1..p9 -> <BACKUP>\fase_b2_particoes_emmc\dev_*.img
```

Resultado: **11/11 arquivos OK**, total **1.119.292.416 B**; re-hash local SHA-256 de cada `.img` conferido contra o hash do stream → `<BACKUP>\fase_b2_particoes_emmc\SELO_INTEGRIDADE_B2.json` (`APROVADO_100_PORCENTO_SHA256`). Só depois disso o tuning foi aplicado.

**Se o dump falhar:** verifique espaço livre em disco no PC (~1,1 GB), timeout por chunk e se a sessão ainda está autenticada; refaça apenas a partição faltante e revalide os hashes.

---

## 14. Passo 11 — Baseline → tuning RPC → `kindle-optd` → Input Boost → A/B

### 14.1 Baseline (antes de qualquer tuning)

Plano `plano_fase2.json` (1 sessão):

1. `SetIdleTimeout 7200`;
2. `RunBenchmark {"amostras_io_mb":8,"rodada":"baseline_pos_b2"}`;
3. `ApplyKernelProfile {"id_perfil":"otimizacao_fiel_plano","parametros":{...},"id_transacao":"tx-otimizacao-001"}`;
4. `RunBenchmark {"amostras_io_mb":8,"rodada":"otimizado_pos_tuning"}`.

Valores baseline medidos (hardware real): leitura seq **97,60 MiB/s**, 4K **5.481,02 IOPS**, 4K p50 **180,833 µs**, pipeline de página p50 **5,8277 ms**, SQLite p50 **4,0 µs**, RAM disponível **210,7 MB**, livre em disco **5,934 GB**, bateria **80% / 1.409 mAh / 3.863 mV / Descarregando**. O RPC aplicou 5 nós sysfs/procfs + 1 processo de indexação/telemetria em nice 19, mas sozinho deixou o scheduler ainda em `cfq`.

### 14.2 Tuning completo (fiel ao plano) — `kindle-optd`

Plano `plano_fase2b.json`:

```json
[
  {"op": "exec", "programa": "/var/local/kindle-controle/bin/kindle-optd", "argumentos": ["aplicar"], "timeout_ms": 120000},
  {"op": "exec", "programa": "/var/local/kindle-controle/bin/kindle-optd", "argumentos": ["status"], "timeout_ms": 30000},
  {"op": "request", "req": {"metodo": "RunBenchmark", "params": {"amostras_io_mb": 8, "rodada": "otimizado_optd"}}},
  {"op": "exec", "programa": "/bin/sh", "argumentos": ["-c", "echo SCHED=$(cat /sys/block/mmcblk1/queue/scheduler); echo RA=$(cat /sys/block/mmcblk1/queue/read_ahead_kb) NR=$(cat /sys/block/mmcblk1/queue/nr_requests) IO=$(cat /sys/block/mmcblk1/queue/iostats); echo SWAP=$(cat /proc/sys/vm/swappiness) VFS=$(cat /proc/sys/vm/vfs_cache_pressure) PAGE=$(cat /proc/sys/vm/page-cluster) WB=$(cat /proc/sys/vm/dirty_writeback_centisecs) EXP=$(cat /proc/sys/vm/dirty_expire_centisecs) MINFREE=$(cat /proc/sys/vm/min_free_kbytes); mount | grep -E '/var/local|/mnt/us' | head -4"], "timeout_ms": 30000}
]
```

`kindle-optd aplicar` executa e registra snapshot LIFO em `/var/run/kindle_opt_snapshot.json` (16 etapas, 15 nós): escalonador **`cfq` → `deadline`**, `read_ahead_kb=128`, `nr_requests=64`, `iostats=0`, `swappiness 60→10`, `vfs_cache_pressure 100→50`, `page-cluster=0`, `dirty_writeback_centisecs=1500`, `dirty_expire_centisecs=4500`, `min_free_kbytes=6144`, remontagem de `/var/local` com `noatime` **mantendo `barrier=1,data=ordered`** (`/mnt/us` já era `noatime`), governor `ondemand` com `up_threshold=65`. Processos de indexação/telemetria ficam isolados (`SCHED_IDLE`/`IONICE idle`/nice 19).

### 14.3 Input Boost (epoll, latência de toque)

```json
[
  {"op": "exec", "programa": "/bin/sh", "argumentos": ["-c", "setsid /var/local/kindle-controle/bin/kindle-optd boost >/mnt/us/boostd.log 2>&1 < /dev/null & echo lancado; sleep 2; cat /mnt/us/boostd.log 2>/dev/null; cat /var/run/kindle-power-boostd.pid 2>/dev/null"], "timeout_ms": 30000},
  {"op": "exec", "programa": "/var/local/kindle-controle/bin/kindle-optd", "argumentos": ["status"], "timeout_ms": 30000}
]
```

Resultado: PID do boost registrado em `/var/run/kindle-power-boostd.pid`, `input_boost.ativo=true` no `status`. É um observador epoll leve: quando há toque, sobe rapidamente a frequência do governor e volta ao repouso — sem processo em polling contínuo.

### 14.4 Resultado A/B (medições reais)

| Medição (hardware real) | Baseline | +RPC profile | +kindle-optd (final) |
|---|---:|---:|---:|
| Leitura sequencial | 97,60 MiB/s | 97,74 | **97,71 MiB/s (+0,1%)** |
| Leitura aleatória 4K | 5.481 IOPS / 180,8 µs | 5.424 / 181,3 µs | **5.521 IOPS / 180,8 µs (+0,7%)** |
| Pipeline de página (CPU) | 5,83 ms | 5,84 | **5,83 ms (0,0%)** |
| RAM disponível | 210,7 MB | 210,7 | 203,8 MB (ruído) |
| Bateria | 80% · 1.409 mAh · 3.863 mV | — | 80% · 1.409 mAh · 3.905 mV |

**Leitura honesta:** o bench curto em cache quente ficou dentro do ruído. **Não declare ganho de vazão**; declare ganho arquitetural de latência sob carga/toque (deadline prioriza leitura da UI; indexador isolado; governor mais responsivo). Nenhuma métrica regrediu de forma relevante. Se aparecer regressão consistente em amostras repetidas, reverta pelo snapshot LIFO e investigue antes de seguir.

**Como reverter o tuning (qualquer um dos caminhos):** scriptlet `reverter_kernel_optd.sh`; RPC `RollbackKernelProfile`; `/var/local/kindle-controle/bin/kindle-optd reverter`; ou simplesmente reiniciar o aparelho (tudo é volátil).

---

## 15. Passo 12 — Testes finais, relatório A/B, parada limpa e encerramento

```powershell
# 1) Testes Rust (proto, kernels, host) + host headless
$env:Path = "<HOME>\.tools\mingw64\bin;<HOME>\.cargo\bin;" + $env:Path
cargo test -p kindle-proto -p kindle-kernels -p kindle-host
# resultado obtido: 2 passed + 1 passed + 2 passed; 0 failed; doc-tests ok
& "<WORKSPACE>\plano-original\bin\kindle-host.exe" --headless --auto-teste
# [AUTO-TESTE HEADLESS OK] Kindle USB: None | Log forense ativo | Estado sincronizado OK  (exit 0)

# 2) Re-hash B2 + selo + relatório comparativo em %
python "<WORKSPACE>\jailbreak-spidercat\scripts\finalizar_relatorio.py"
# gera <WORKSPACE>\jailbreak-spidercat\relatorios\Relatorio_Comparativo_B2_Tuning.txt
# e cópia em <BACKUP>\relatorios\Relatorio_Comparativo_B2_Tuning.txt

# 3) Parada limpa do daemon
python "<WORKSPACE>\jailbreak-spidercat\scripts\krpc_cliente.py" "<IP_KINDLE>:19443" "<WORKSPACE>\jailbreak-spidercat\scripts\plano_stop.json" "<WORKSPACE>\jailbreak-spidercat\relatorios\krpc_stop.json"
# {"status": "DaemonStopping", "dados": {...}}
# conferir que a porta fechou:
python -c "import socket; s=socket.socket(); s.settimeout(3); print('porta19443_aberta=', s.connect_ex(('<IP_KINDLE>',19443))==0)"
# porta19443_aberta= False
```

**Relatório final (duas cópias obrigatórias):** `<WORKSPACE>\jailbreak-spidercat\relatorios\Relatorio_Comparativo_B2_Tuning.txt` e `<BACKUP>\relatorios\Relatorio_Comparativo_B2_Tuning.txt` — título, data, comparativo baseline × otimizado em `%`, estado aplicado, leitura honesta e instruções de reversão.

**Encerramento:** pause/atualize a automação de checagem periódica para não gerar ruído. Se — e somente se — o operador tiver ordenado o desligamento do PC, execute-o como **último comando absoluto** (`shutdown /s /f /t 30`), depois de salvar tudo. No caso original isso foi feito com aviso de 30 s.

**Como reoperar após reboot do Kindle:** os binários persistem em `<DRIVE>:\extensions\controle_distancia\` e `/var/local/kindle-controle\bin\`; tuning/boost **não** persistem. Com Wi-Fi ligado, tocar `lancar_controle_distancia.sh`, varrer a rede pela porta 19443 e rodar `krpc_cliente.py` com os planos `plano_*.json`. Opcional moderno: na barra de pesquisa do Kindle, `;kpm update`, `;kpm install jobman` (SSH/bateria/recuperação) e `;kpm install koreader` — só faça se o operador pedir e houver alguém para digitar no aparelho.

---

## 16. Mapa de arquivos (sanitizado)

| Caminho | Conteúdo |
|---|---|
| `<WORKSPACE>\plano-original\` | Árvore fiel do plano (7 crates, `bin\` com os 5 binários, `pacote-deploy\`, `.cargo\config.toml`, `iniciar.bat`, `opencode.json`, `.kindle-sync\pareamento.key`) |
| `<WORKSPACE>\jailbreak-spidercat\` | `INSTRUCOES_OPERADOR.md`, `ESTADO_PROCESSO.md`, `checagens.log`, `pacote\spidercat.azw3`, `para-copiar-apos-jb\*.sh`, `host\kindle_ssh.py` (auxiliar SSH não usado no fluxo final), `scripts\` (`etapa0_backup`, `preencher_anti_ota`, `reconstruir_plano_original`, `montar_pacote`, `scan_krpc`, `krpc_exec_mcp`, `krpc_cliente`, `finalizar_relatorio`, `plano_*.json`, `chamadas_baseline.json`), `relatorios\krpc_*.json` |
| `<PASTA_PROJETO_V2_USB>\` | Projeto v2 “só USB” do chat original (`crates\kindle-host`+`kindle-kernels`, `bin\kindle-host.exe` direcionado) — mantido intacto, não confundir com `plano-original\` |
| `<BACKUP>\` | `SELO_INTEGRIDADE_B1.json`, `manifesto_sha256.json`, `fase_b1_usb\`, `fase_b1b_pos_otimizacao_<AAAAMMDD>\`, `fase_b2_particoes_emmc\` (+ `SELO_INTEGRIDADE_B2.json`), `relatorios\` |
| Kindle (`<DRIVE>:\`) | `documents\spidercat.azw3`, `privesc_marker.txt`, `documents\JAILBROKEN.txt`, `libkh\`, `extensions\controle_distancia\` (binários+scripts+chave em `/mnt/us`), cópia executável em `/var/local/kindle-controle\bin\`, scriptlets em `documents\` |

---

## 17. Checklist condensado (ordem exata)

1. Conectar USB; conferir `version.txt`, serial no PnP e inventário (seção 4).
2. B1 íntegro (211/211) + snapshot B1b com manifesto (seção 5).
3. Confirmar método no wizard para o FW (seção 6).
4. Baixar SpiderCat oficial, conferir SHA-256, copiar para `documents\`, encher `fill_disk` até sobrar 50–110 MB livres (seção 7).
5. Único passo manual: ejetar → Wi-Fi ligado → abrir SpiderCat → aguardar reboot → reconectar e conferir marcadores de JB (seção 7).
6. Reconstruir/obter o projeto fiel do plano, compilar ARMv7 e validar ELF estático (seções 8–9).
7. Montar pacote + chave de pareamento, copiar extensão e scriptlets, apagar `fill_disk` (seção 10).
8. Tocar `instalar_e_lancar_controle.sh`; relançar com Wi-Fi ligado; confirmar `INERTE` → `iniciar` (seção 11).
9. Varrer a rede pela porta 19443, conectar KRPC, `PingStatus` OK, `SetIdleTimeout` (seção 12).
10. Dump B2 das 11 partições + re-hash local + selo (seção 13) — **antes** de qualquer tuning.
11. Baseline → `ApplyKernelProfile` → `kindle-optd aplicar` → Input Boost → bench final; interpretar com honestidade (seção 14).
12. Relatório A/B em duas cópias; `cargo test` + `--headless --auto-teste`; `StopDaemon` + porta fechada; pausar automação (seção 15).
13. Só então — e apenas se ordenado — desligar o PC como último comando; nunca ejetar o Kindle por conta própria.

---

## 18. Armadilhas reais encontradas (para você não repetir)

| Armadilha | Sintoma | Solução aplicada |
|---|---|---|
| KUAL clássico obsoleto no FW 5.18 (`hdnext`) | KUAL não abre / não executa | Usar scriptlet oficial (`;kpm` ou `.sh` via documento) |
| `/mnt/us` é `fuse.fsp` com `noexec` | Daemon não sobe a partir de `extensions/` | Copiar binários para `/var/local/kindle-controle/bin/` (ext3 rw executável) |
| Wi-Fi desligado no lançamento | Daemon vivo mas inalcançável | Relançar com Wi-Fi ligado; o daemon não liga rádio |
| MCP `kindle-host.exe mcp` | `stream did not contain valid UTF-8` em `tools/call` | Usar `krpc_cliente.py` direto via Python |
| `cargo`/`rustc` fora do PATH em novas sessões | “cargo não reconhecido” | Prefixar `<HOME>\.cargo\bin` e `.tools\mingw64\bin` |
| Toolchain MSVC ausente | Link falha | Usar `stable-x86_64-pc-windows-gnu` + `rust-lld` |
| `lstrip("./")` ao normalizar caminhos | 3 falsos “ausentes” no manifesto | Normalizar com `removeprefix`/`Path` |
| Tuning aplicado sem dump B2 | Perde a linha de base forense | Sempre selar B2 antes |
| Declarar ganho com bench ruidoso | Relatório enganoso | Repetir amostras; reportar % com leitura honesta; focar no ganho de latência sob carga |
| `VACUUM` em SQLite sem checar magic | Corrupção | Validar header `SQLite format 3\0` antes |
| `SetIdleTimeout` não renovado | Sessão expira / tela dorme | Reaplicar timeout em cada sessão longa |

---

## 19. Critérios de aceitação finais (o que provar antes de dizer “concluído”)

- [ ] `SELO_INTEGRIDADE_B1.json` = 211/211 arquivos, 0 divergências.
- [ ] Snapshot B1b com manifesto e restaurador de emergência.
- [ ] Marcadores de jailbreak presentes; `privesc_marker.txt` com `uid=0 euid=0`.
- [ ] 4 binários ARMv7 ELF32 `EM_ARM` estáticos, hashes PC×Kindle idênticos; `kindle-host.exe` passou no auto-teste.
- [ ] Daemon respondeu `PingStatus`, aceitou `SetIdleTimeout` e foi parado com `StopDaemon`; porta 19443 fechada conferida.
- [ ] `SELO_INTEGRIDADE_B2.json` com 11/11 partições re-hashadas.
- [ ] Snapshot LIFO com 16 etapas; tuning ativo (`deadline`, `swappiness=10`, `/var/local` noatime com `barrier=1`, `up_threshold=65`, Input Boost ativo) e reversão documentada.
- [ ] Relatório A/B em `%` salvo nos dois destinos, sem dados sensíveis.
- [ ] Automação periódica pausada; encerramento do PC (se ordenado) como último comando.

---

# Parte II — Evolução Pós-Acesso Total: Kindle Rust OS, Kernel, Energia e Arquitetura em 5 Camadas

> **Escopo desta Parte II:** documenta todas as descobertas de engenharia de kernel, drivers, gerenciamento de energia e arquitetura de interface obtidas **após** o acesso root (Parte I), durante a construção e estabilização do **Kindle Rust OS** (interface nativa direta no `/dev/fb0` EPDC) no Kindle Paperwhite 4 (`PQ94WIF`, kernel `4.1.15-lab126`, firmware `5.18.1.1.1`). Nenhuma seção da Parte I foi apagada; os itens abaixo estendem o manual cirúrgico para reutilização segura por outro agente ou engenheiro.

---

## 20. Exclusividade real de interface (`stop lab126_gui` + `stop x`) e escape seguro

### 20.1 Por que `stop lab126_gui` sozinho não basta no FW 5.18

Ao encerrar apenas o framework Java/UI principal com `stop lab126_gui`, a pilha gráfica X11 da Amazon (`Xorg`, `awesome`, `blanket` e serviços auxiliares) permanece em memória, consumindo RAM, ciclos de CPU e interceptando eventos de entrada ou tentando redesenhar o framebuffer.

Para exclusividade total e liberação máxima de memória:

```sh
# Entrar em modo exclusivo Kindle Rust OS (modo_ultra_rapido.sh)
stop lab126_gui
stop x
# Verificação esperada: zero processos Xorg/awesome/blanket ativos
# Resultado medido em hardware real: MemAvailable = 407.788 kB (~398,2 MiB livres = 81,2% de 512 MB RAM)
```

### 20.2 Rota de escape obrigatória para a interface original da Amazon

A interface da Amazon deve permanecer preservada como fallback de segurança. Para restaurá-la sem conflito:

```sh
# Encerrar o shell Rust, restaurar X11 e só então subir o framework Java
start x
sleep 2
start lab126_gui
```

- **Seletor de boot/reinício:** ao iniciar o aparelho, o usuário escolhe explicitamente entre **Interface Otimizada (Rust)** ou **Interface Amazon** — garantindo que as duas interfaces **nunca** rodem simultaneamente.
- **Trava de instância única em kernel (`main.rs`):** o executável `kindle-reader-fb` adquire `flock(LOCK_EX | LOCK_NB)` em `/var/run/kindle-reader-fb.lock`. Tentativas concorrentes encerram imediatamente, impedindo corrupção de tela no `/dev/fb0`.
- **Execução em segundo plano via KRPC (`ExecCommand`):** nunca iniciar scripts persistentes com `nohup ... &` puro pelo RPC (os descritores `stdout`/`stderr` permanecem presos ao pipe e causam `EXEC_TIMEOUT` de 30–40 s). Usar sempre:

```sh
setsid /var/local/kindle-controle/bin/modo_ultra_rapido.sh --direto </dev/null >/dev/null 2>&1 &
```

---

## 21. Suspensão profunda (`PM_SUSPEND_MEM`), driver `goodix-ts` (`/proc/touch`) e botão Power

### 21.1 Descoberta no `/var/log/messages`: por que `powerd` ignora o botão Power

Com `lab126_gui` parado, o daemon `powerd` da Amazon perde o barramento `com.lab126.kaf` e registra:

```text
The name com.lab126.kaf was not provided
Splash screen is on. Ignoring power button
```

Consequentemente, depender de `lipc-wait-event` ou do `powerd` nativo para dormir/acordar falha. A suspensão deve ser controlada diretamente pelo binário Rust via sysfs/procfs (`hardware_pw4.rs`).

### 21.2 Protocolo obrigatório do controlador tátil `goodix-ts` (`gtp`)

No PW4 (`4.1.15-lab126`), gravar `mem` em `/sys/power/state` sem preparar o controlador de toque faz o `goodix-ts` acordar **inerte** (teclado/toque totalmente travados após o retorno). A sequência validada em hardware real (confirmada via `dmesg`) é:

1. **Antes de suspender:**
   - Zerar o brilho da luz frontal: `echo 0 > /sys/class/backlight/max77696-bl/brightness`.
   - Travar explicitamente o controlador de toque: `echo lock > /proc/touch`.
   - Disparar suspensão profunda de RAM: `echo mem > /sys/power/state` (a chamada bloqueia até o wake físico por botão Power ou sensor Hall da capa magnética).
2. **Imediatamente ao acordar:**
   - Reativar o controlador de toque: `echo unlock > /proc/touch`.
   - Log real observado no `dmesg` (~293 ms de retorno completo): `GTP power on → Guitar reset → GTP wakeup sleep → Esd started`.
   - Restaurar o nível anterior de brilho no backlight e redesenhar a tela de bloqueio (PIN).

### 21.3 Desduplicação de `KEY_POWER` e eliminação do *ghost re-suspend*

Duas particularidades de hardware foram descobertas nos nós `/dev/input/`:

- **Emissão duplicada:** tanto `event0` (`snvs-powerkey`) quanto `event1` (`bd71827-power`) reportam `KEY_POWER`.
- **Soltura órfã ao acordar:** ao pressionar Power para acordar o Kindle, o kernel consome a borda de subida no wake e entrega ao userspace apenas o evento de soltura `(KEY_POWER, valor = 0)` sem um `valor = 1` correspondente. Sem filtro, o aplicativo interpreta esse `0` como novo pedido de suspensão e volta a dormir na hora (obrigando o usuário a apertar Power 2–3 vezes).

**Correção implementada (`shell_fb.rs` + `hardware_pw4.rs`):**

1. Rastrear explicitamente se houve `KEY_POWER` com `valor == 1` **após** o despertar; descartar qualquer `(KEY_POWER, valor == 0)` órfão.
2. Aplicar guarda monotônica (`std::time::Instant`) de **`2 s`** após sair de `PM_SUSPEND_MEM` antes de aceitar nova transição para suspensão.
3. **Timeout de segurança na tela de bloqueio (`bloqueio_ui.rs`):** se o usuário permanecer **`> 5 min`** na tela de PIN sem digitar, o dispositivo retorna automaticamente a `PM_SUSPEND_MEM`.
4. **Gestão de senha e reset:** tela inicial suporta alteração de PIN (`senha atual → nova senha`) e formatação completa de recuperação (redefine temporariamente o PIN para `0000` e exige cadastro imediato de novo PIN pessoal).

---

## 22. Diagnóstico forense de bateria e 3 perfis selecionáveis (`cpufreq` + Upstart + Wi-Fi)

### 22.1 Causas reais de dreno identificadas em campo

Uma auditoria de energia em tempo real no PW4 rodando o shell Rust revelou três fontes ocultas de consumo:

1. **CPU travada em `996 MHz` no boot:** o perfil padrão deixava `scaling_governor=performance` (frequência máxima 100% do tempo, mesmo parado lendo).
2. **Respawn automático do Upstart ao conectar no Wi-Fi:** matar `phd`, `tmd` e serviços de telemetria/nuvem com `killall -9` fazia o **Upstart** relançá-los imediatamente, mantendo pacotes UDP periódicos (`sending_still_here` a cada ~27 s) e impedindo o repouso do rádio.
3. **Rádio Wi-Fi em potência máxima:** `wlan0` operava com `Tx-Power=31 dBm` e `power save` desativado.

### 22.2 Mitigações aplicadas e perfis persistentes

- **Parada correta via Upstart (antes de qualquer `killall`):**

```sh
for svc in phd tmd ttsorchestrator todo stored acedropboxd kindle-optd; do
  stop "$svc" 2>/dev/null || true
done
```

- **Otimização de rádio Wi-Fi:** redução de potência de transmissão para `10–12 dBm` + `iwconfig wlan0 power on` quando conectado, e Modo Avião dedicado na barra/configurações.
- **Auto-Dim dinâmico:** reduz o brilho automaticamente por inatividade antes de desligar a tela.
- **3 Perfis de Desempenho selecionáveis nas Configurações (`PerfilDesempenho`):**

| Perfil | Governor `cpufreq` | Frequência / Tuning | Auto-Dim | Tempo de Tela | Poll UI | Uso indicado |
|---|---|---|---|---|---|---|
| **Ultra Econômico** | `powersave` | `396 MHz` fixo | `60 s` | `5 min` | `3,0 s` | Máxima autonomia em leitura longa |
| **Balanceado** *(padrão)* | `ondemand` | `396 ↔ 996 MHz`, `up_threshold=55`, `sampling_rate=40000`, `sampling_down_factor=1`, `ignore_nice_load=1` | `2 min` | `10 min` | `1,5 s` | Equilíbrio diário entre fluidez e bateria |
| **Ultrarrápido** | `performance` | `996 MHz` fixo | `5 min` | Configurável | `1,0 s` | Navegação intensa, busca e PDFs pesados |

---

## 23. Integração KOReader sem corte de página, última página e dreno `evdev` pós-leitura

### 23.1 Eliminação de corte em PDFs e persistência automática de leitura

A configuração padrão do KOReader ativava recorte automático (`DKOPTREADER_CONFIG_TRIM_PAGE = 1`) e rolagem contínua (`kopt_page_scroll = 1`), cortando margens e linhas de documentos técnicos. Correções aplicadas:

- **`/mnt/us/koreader/defaults.persistent.lua`:** define `DKOPTREADER_CONFIG_TRIM_PAGE = 0`, `DKOPTREADER_CONFIG_PAGE_SCROLL = 0`, `zoom_mode = "page"` e margens seguras como padrão global (e ajuste equivalente nos `.sdr/metadata.pdf.lua` existentes).
- **`/mnt/us/koreader/settings.reader.lua`:** `save_document = "always"` garantindo gravação imediata do progresso ao fechar o livro.
- **Limpeza de alerta recorrente de atualização:** remover `update_once.marker` e manter `/var/tmp/koreader.sh` sincronizado com o script de entrada.
- **Retorno à última página e ordenação por envio (`biblioteca_ext.rs` / `indexador_rapido.rs`):** execução de `sync` ao retornar do leitor, leitura/gravação da chave `ultima_pagina` e filtro de ordenação por data de envio do arquivo (`DataEnv` via `mtime`).

### 23.2 Correção do loop infinito de reabertura pós-KOReader

**Sintoma real:** após abrir um documento (especialmente a partir do modo Lista ou da Busca) e sair do KOReader, o mesmo documento reabria sozinho em loop contínuo.

**Causa raiz:** o descritor `/dev/input/event2` (touchscreen) permanecia aberto no `kindle-reader-fb` enquanto o KOReader assumia a tela. Os toques feitos dentro do KOReader (inclusive o toque em "Sair") acumulavam no *ring buffer* do kernel; ao retornar, o `kindle-reader-fb` lia imediatamente essas coordenadas antigas sobre a linha do livro e disparava nova abertura.

**Solução definitiva (`shell_fb.rs` + `hardware_pw4.rs`):**
- Ao retornar do processo filho KOReader, sinalizar `voltou_do_koreader = true`.
- Fechar e reabrir integralmente `ColetorEvdevLinux`, descartando o *ring buffer* acumulado, e drenar quaisquer eventos residuais por `150 ms` antes de processar novos toques.

---

## 24. Arquitetura modular em 5 camadas, motor Aero E-Ink (`Q16`) e evolução de UX

### 24.1 Organização do código-fonte (`ARQUITETURA.md`)

O shell nativo foi refatorado de um módulo monolítico para **5 camadas desacopladas**, com `libc` isolado exclusivamente para alvos Linux no `Cargo.toml` (permitindo `cargo test` nativo no Windows sem atrito, `21/21` testes passando com `0` warnings):

| Camada | Módulos Rust (`rust/`) | Responsabilidade |
|---|---|---|
| **1. Entrada e Ciclo de Vida** | `main.rs`, `supervisor.rs` | Bootstrap, trava `flock`, supervisão e encerramento limpo |
| **2. Hardware PW4** | `hardware_pw4.rs`, `epdc_fb.rs` | `sysfs`, `cpufreq`, `/proc/touch`, `PM_SUSPEND_MEM`, `ioctl` MXCFB/EPDC |
| **3. Motor Gráfico e Mídia** | `ui_moderna.rs`, `capas_kcov.rs`, `kindle_kernels.rs` | Motor Aero `Q16`, Bayer 4×4, cache `.kcov` Y4, inversão NEON 16B |
| **4. Dados e Indexação** | `biblioteca_ext.rs`, `indexador_rapido.rs`, `documento.rs` | Varredura de documentos, ordenação (`DataEnv`, título, progresso), leitura de metadados `.sdr` |
| **5. Telas e Orquestração UI** | `shell_fb.rs`, `config_ui.rs`, `busca_ui.rs`, `wifi_ui.rs`, `bloqueio_ui.rs` | Biblioteca (Grade 3×3 e Lista), Configurações, Pesquisa, Wi-Fi e Bloqueio PIN |

### 24.2 Motor gráfico Aero E-Ink (`ui_moderna.rs`) e benchmarks reais

Para oferecer visual moderno (cantos arredondados, cartões elevados com sombra projetada, realces vítreos, chaves `ON/OFF` de `112×46 px` e barras cápsula) sem degradar o Cortex-A9 de 1 núcleo:

- **Zero ponto flutuante e zero divisão ARM por pixel:** aritmética de ponto fixo `Q16` (elimina chamadas `__aeabi_idiv`), dithering ordenado Bayer 4×4 gravado em blocos de 4 bytes, tabela de cantos arredondados `O(r)` na pilha e truncamento de texto sem alocação (`Cow<'a, str>`).
- **Métricas aferidas no PW4 real:**
  - Tempo de renderização de quadro: caiu de `25,48 ms` para **`4,03 ms`** (`ondemand`) / **`7,08 ms`** (`396 MHz`).
  - Memória residente (`VmRSS`): **`2,75 MB`** em **1 única thread**.
  - Tamanho do binário estático musl ARMv7 NEON (`kindle-reader-fb`): **`~692 KiB`**.

### 24.3 Evolução de usabilidade e recursos na interface nativa

- **Configurações em 2 páginas com 13 cartões exclusivos (`config_ui.rs`):** cada função ocupa seu próprio cartão dedicado (sem dividir esquerda/direita em cartões sobrecarregados), incluindo Modo Escuro, Perfil de Desempenho, Modo Avião, Tempo de Tela, Controle a Distância sob demanda, Alterar Senha, Formatação/Reset, Sobre/Diagnóstico e Voltar para Interface Amazon.
- **Legibilidade em E-Ink 300 PPI:** fontes ampliadas para `scale 3` (`36 px`) nos rótulos do rodapé e modo Lista, e piso `scale 2` (`24 px`) nos subrótulos de Luz/Ordem/Wi-Fi e títulos em 2 linhas na grade 3×3.
- **Visualização dupla da Biblioteca:** botão no cabeçalho alterna instantaneamente entre **Grade 3×3 com capas `.kcov`** e **Lista limpa sem ícones**.
- **Pesquisa incremental (`busca_ui.rs`):** teclado QWERTY nativo com dobragem de acentos `pt-BR` que filtra o acervo automaticamente a partir de **`>= 3` letras**.
- **Gerenciador Wi-Fi completo (`wifi_ui.rs`):** varredura de redes próximas, seleção de SSID e digitação de senha WPA/WPA2 direto na interface Rust.
- **Biblioteca limpa:** scriptlets administrativos ficam ocultos da grade de livros; o Controle a Distância (KRPC) é ligado/desligado diretamente no painel de Configurações (permanecendo `0%` CPU quando desligado, ou mantido ativo se o operador assim solicitar).

---

## 25. Armadilhas adicionais pós-acesso (complemento à seção 18)

| Armadilha | Sintoma real | Solução aplicada |
|---|---|---|
| `stop lab126_gui` sem `stop x` | `Xorg`, `awesome` e `blanket` continuam consumindo RAM e disputando tela | Executar sempre `stop lab126_gui` + `stop x` (e `start x; sleep 2; start lab126_gui` no escape) |
| Depender de `powerd` com UI Amazon parada | `/var/log/messages` loga `Splash screen is on. Ignoring power button` | Controlar `PM_SUSPEND_MEM` direto pelo binário Rust |
| Suspender sem travar/destravar `/proc/touch` | Touchscreen `goodix-ts` acorda 100% travado após `PM_SUSPEND_MEM` | Executar `echo lock > /proc/touch` antes de `mem` e `echo unlock > /proc/touch` imediatamente no retorno |
| `KEY_POWER` duplicado (`event0`/`event1`) + soltura órfã `(KEY_POWER, 0)` | Ao apertar Power para acordar, o Kindle volta a suspender na mesma hora | Exigir `valor == 1` prévio na sessão acordada + guarda monotônica de `2 s` pós-wake |
| `/dev/input/event2` aberto durante execução do KOReader | Loop infinito reabrindo o mesmo livro após sair do KOReader (Lista/Busca) | Marcar `voltou_do_koreader = true`, reabrir `ColetorEvdevLinux` e drenar eventos por `150 ms` |
| Matar `phd`/`tmd` só com `killall -9` | Upstart relança os serviços ao conectar Wi-Fi (`sending_still_here` a cada 27 s) | Parar formalmente via `stop <servico>` no Upstart + baixar `Tx-Power` para `10–12 dBm` |
| Lançar script em background com `nohup ... &` via KRPC `ExecCommand` | Comando estoura `EXEC_TIMEOUT` (30–40 s) por manter `stdout`/`stderr` abertos | Usar `setsid <script> </dev/null >/dev/null 2>&1 &` |
| `pidof sh` dentro de um script `sh -c` | Mata o próprio shell da execução remota | Ignorar `ME=$$` e validar prefixo exato em `/proc/<pid>/cmdline` |
| `lipc-wait-event` com eventos separados por espaço | Sai com código `1` sem aguardar eventos | Usar vírgula (`ev1,ev2`) se necessário, ou eliminar dependência via suspensão direta em kernel |
| Padrão `TRIM_PAGE = 1` e `update_once.marker` no KOReader | PDFs com texto cortado nas bordas e pop-up recorrente de script atualizado | Fixar `defaults.persistent.lua` (`TRIM_PAGE = 0`, `zoom_mode = "page"`), `save_document = "always"` e sincronizar `/var/tmp/koreader.sh` |

---

## 26. Critérios de aceitação estendidos (complemento à seção 19)

- [ ] Modo exclusivo confirmado no PW4: `AMAZON_X_PIDS=NENHUM` e `MemAvailable >= 380 MB` (~80% de RAM livre).
- [ ] Trava `flock` ativa em `/var/run/kindle-reader-fb.lock` (segunda instância recusada sem corromper o `/dev/fb0`).
- [ ] Ciclo completo de suspensão (`Power` e capa magnética) validado: `lock` → `PM_SUSPEND_MEM` → `unlock` (`/proc/touch`), retornando à tela de PIN sem travamento tátil nem *ghost re-suspend*.
- [ ] Retorno do KOReader (a partir da Grade 3×3, Lista e Busca) sem reabertura em loop, sem corte de páginas e restaurando a última página lida.
- [ ] 3 perfis de desempenho (`Ultra Econômico`, `Balanceado`, `Ultrarrápido`) alternando `scaling_governor`, Auto-Dim e timeout corretamente, com serviços Upstart de nuvem parados.
- [ ] Configurações em 2 páginas (13 cartões exclusivos), pesquisa `>= 3` letras com acentos `pt-BR`, Wi-Fi interativo e rota de escape funcional para a interface Amazon.
- [ ] Compilação ARMv7 NEON musl estática com `0` warnings, `cargo test` (`21/21` OK) e auditoria de privacidade com `0` ocorrências de dados pessoais/sensíveis.

*Fim do manual (Partes I e II). Execute na ordem, pare em cada gate que falhar, registre as evidências e preserve sempre a rota de reversão e os backups selados por SHA-256.*
