# Relatório de como ter acesso total ao Kindle — manual cirúrgico para outro modelo de IA

> **Destinatário:** modelo de IA/agente de código (com terminal PowerShell, leitura/escrita de arquivos, rede e capacidade de pedir uma única ação física ao operador quando inevitável). Este documento ensina **exatamente** o que foi feito, em que ordem, com quais ferramentas, comandos, códigos, links e critérios de validação.  
> **Aparelho-alvo deste relato:** Kindle Paperwhite 4, 10ª geração (`PQ94WIF`), 8 GB · serial `<SERIAL>` (anonimizado) · firmware `5.18.1.1.1 (476968 023)` · kernel Linux `4.1.15-lab126` · i.MX6 SoloLite ARMv7 Cortex-A9 1 núcleo · 512 MB RAM (`MemTotal: 502340 kB`) · eMMC `mmcblk1` 7.456 MiB.  
> **Data da execução original:** dezembro/2026, em Windows 10 x64 + PowerShell 5.1 (ambiente local do operador; dados de máquina omitidos).  
> **Resultado obtido:** root ativo via SpiderCat (`jb.sh v2.7.0`), Controle a Distância KRPC (próprio do plano) implantado e validado, backups B1+B2 selados por SHA-256, tuning de kernel/energia reversível aplicado, relatório A/B %, testes aprovados e daemon parado de forma limpa.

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

*Fim do manual. Execute na ordem, pare em cada gate que falhar, registre as evidências e mantenha o aparelho acordado até o último teste.*
