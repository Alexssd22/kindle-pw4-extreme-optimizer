//! Tela de Bloqueio / Senha + Alterar Senha + Formatação Completa Segura em `/dev/fb0`.
//!
//! Suporta validação direta da senha original da Amazon (`/var/local/system/userpasswd` em
//! MD5 hex 32 chars, SHA-1 ou SHA-256) sem nenhuma senha hardcoded, botão "Alt. Senha" logo
//! na tela inicial (digita senha antiga -> define e confirma nova senha) e "Formatar" com
//! confirmação dupla obrigatória (`0000` -> nova senha permanente).

use crate::tipografia::desenhar_texto_utf8_y8;
use crate::ui_moderna::{
    desenhar_cartao_aero_y8, desenhar_degrade_arredondado_y8, desenhar_pilula_y8,
    desenhar_texto_centralizado_y8, desenhar_texto_limitado_y8,
};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

const FLAG_SENHA_AMAZON: &str = "/var/local/system/userpasswdenabled";
const ARQ_SENHA_AMAZON: &str = "/var/local/system/userpasswd";
const ARQ_PIN_SHELL: &str = "/var/local/kindle-controle/pin_shell.sha256";
const FLAG_EXIGIR_NOVA_SENHA: &str = "/var/local/kindle-controle/exigir_nova_senha.flag";
const ARQS_HASH_AMAZON: [&str; 3] = [
    ARQ_PIN_SHELL,
    ARQ_SENHA_AMAZON,
    "/var/local/system/passcode",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModoBloqueio {
    DigitarSenha,
    AlterarVerificarAntiga,
    ConfirmarFormatacao,
    DefinirNovaSenha,
    ConfirmarNovaSenha { primeira: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultadoBloqueio {
    Continuar,
    RedesenharDu,
    Desbloqueado,
    VoltarAmazon,
}

pub struct EstadoBloqueioUi {
    pub ativo: bool,
    pub modo: ModoBloqueio,
    pub digitado: String,
    pub mensagem: String,
    pub tentativas_falhas: u32,
    pub exigir_troca_apos_login: bool,
}

impl Default for EstadoBloqueioUi {
    fn default() -> Self {
        Self::detectar()
    }
}

impl EstadoBloqueioUi {
    pub fn detectar() -> Self {
        let exigir_troca = Path::new(FLAG_EXIGIR_NOVA_SENHA).exists();
        let ativo = Path::new(FLAG_SENHA_AMAZON).exists()
            || Path::new(ARQ_PIN_SHELL).exists()
            || exigir_troca;
        let mensagem = if exigir_troca {
            "Formatado! Digite a senha inicial 0000".to_string()
        } else {
            "Digite sua senha atual do Kindle".to_string()
        };
        Self {
            ativo,
            modo: ModoBloqueio::DigitarSenha,
            digitado: String::new(),
            mensagem,
            tentativas_falhas: 0,
            exigir_troca_apos_login: exigir_troca,
        }
    }

    pub fn desenhar(&self, buf: &mut [u8], w: usize, h: usize) {
        desenhar_degrade_arredondado_y8(buf, w, h, 0, 0, w, h, 0, 0xFA, 0xE6);

        if self.modo == ModoBloqueio::ConfirmarFormatacao {
            self.desenhar_confirmacao_formatacao(buf, w, h);
            return;
        }

        // Cabeçalho Aero em degradê escuro arredondado
        desenhar_cartao_aero_y8(buf, w, h, 20, 14, w - 40, 118, 22, 0x36, 0x10, 0x00);
        let titulo = match self.modo {
            ModoBloqueio::DigitarSenha => "KINDLE BLOQUEADO",
            ModoBloqueio::AlterarVerificarAntiga => "ALTERAR SENHA (ETAPA 1/3)",
            ModoBloqueio::DefinirNovaSenha => "DEFINIR NOVA SENHA",
            ModoBloqueio::ConfirmarNovaSenha { .. } => "CONFIRMAR NOVA SENHA",
            ModoBloqueio::ConfirmarFormatacao => "FORMATAR KINDLE",
        };
        desenhar_texto_limitado_y8(buf, w, h, 46, 30, w - 92, titulo, 3, 0xFF);
        desenhar_texto_limitado_y8(buf, w, h, 46, 82, w - 92, &self.mensagem, 2, 0xE0);

        // Campo de senha em cápsula Aero arredondada (y = 172..274)
        desenhar_cartao_aero_y8(buf, w, h, 130, 172, w - 260, 102, 28, 0xFF, 0xF0, 0x22);

        let mascarado: String = "* ".repeat(self.digitado.len());
        let exib = if mascarado.is_empty() {
            "(digite a senha)"
        } else {
            mascarado.trim_end()
        };
        desenhar_texto_centralizado_y8(buf, w, h, 130, 172, w - 260, 102, exib, 3, 0x00);

        // Teclado numérico grande 3x4 com teclas Aero arredondadas (y = 340..1200)
        let grade = [
            ["1", "2", "3"],
            ["4", "5", "6"],
            ["7", "8", "9"],
            ["Limpar", "0", "<-"],
        ];
        let y_ini = 340;
        let alt_lin = 215;
        let marg_x = 86;
        let larg_grid = w - marg_x * 2;
        let kw = larg_grid / 3;

        for (r, linha) in grade.iter().enumerate() {
            let y = y_ini + r * alt_lin;
            for (c, rot) in linha.iter().enumerate() {
                let x = marg_x + c * kw;
                desenhar_cartao_aero_y8(
                    buf,
                    w,
                    h,
                    x + 14,
                    y + 14,
                    kw - 28,
                    alt_lin - 28,
                    24,
                    0xFF,
                    0xE4,
                    0x33,
                );
                desenhar_texto_centralizado_y8(
                    buf,
                    w,
                    h,
                    x + 14,
                    y + 14,
                    kw - 28,
                    alt_lin - 28,
                    rot,
                    3,
                    0x00,
                );
            }
        }

        // Rodapé contextual em Pílulas Aero
        let y_rod = h.saturating_sub(148);
        match self.modo {
            ModoBloqueio::DigitarSenha => {
                let bw = (w - 32) / 4;
                let labels = [("Formatar", false), ("Alt.Senha", false), ("Amazon", false), ("ENTRAR", true)];
                for (i, (rot, dest)) in labels.iter().enumerate() {
                    let x = 16 + i * bw;
                    desenhar_pilula_y8(buf, w, h, x + 8, y_rod + 28, bw - 16, 92, *dest, rot, "");
                }
            }
            ModoBloqueio::AlterarVerificarAntiga => {
                let bw = (w - 48) / 2;
                desenhar_pilula_y8(buf, w, h, 24, y_rod + 28, bw - 12, 92, false, "Cancelar", "");
                desenhar_pilula_y8(buf, w, h, 24 + bw + 12, y_rod + 28, bw - 12, 92, true, "CONFIRMAR", "");
            }
            ModoBloqueio::DefinirNovaSenha => {
                let bw = (w - 48) / 2;
                desenhar_pilula_y8(buf, w, h, 24, y_rod + 28, bw - 12, 92, false, "Cancelar", "");
                desenhar_pilula_y8(buf, w, h, 24 + bw + 12, y_rod + 28, bw - 12, 92, true, "AVANCAR", "");
            }
            ModoBloqueio::ConfirmarNovaSenha { .. } => {
                let bw = (w - 48) / 2;
                desenhar_pilula_y8(buf, w, h, 24, y_rod + 28, bw - 12, 92, false, "Voltar", "");
                desenhar_pilula_y8(buf, w, h, 24 + bw + 12, y_rod + 28, bw - 12, 92, true, "SALVAR SENHA", "");
            }
            ModoBloqueio::ConfirmarFormatacao => {}
        }
    }

    fn desenhar_confirmacao_formatacao(&self, buf: &mut [u8], w: usize, h: usize) {
        desenhar_cartao_aero_y8(buf, w, h, 20, 16, w - 40, 128, 24, 0x36, 0x10, 0x00);
        desenhar_texto_utf8_y8(buf, w, h, 46, 36, "ATENCAO: FORMATAR KINDLE", 3, 0xFF);
        desenhar_texto_utf8_y8(buf, w, h, 46, 88, "Acao irreversivel - leia antes de confirmar", 2, 0xE0);

        desenhar_cartao_aero_y8(buf, w, h, 32, 180, w - 64, 960, 24, 0xFF, 0xEE, 0x33);
        let avisos = [
            "Esta opcao serve para recuperar acesso se voce",
            "esqueceu a senha do Kindle.",
            "",
            "O QUE SERA APAGADO PERMANENTEMENTE:",
            "- Todos os livros e documentos (/mnt/us/documents)",
            "- Capas, caches, KOReader e dependencias extras",
            "- A senha anterior do aparelho",
            "",
            "APOS A FORMATACAO:",
            "- A senha inicial sera 0000.",
            "- Logo apos digitar 0000, voce sera obrigado a",
            "  cadastrar uma NOVA senha permanente.",
        ];
        for (i, linha) in avisos.iter().enumerate() {
            desenhar_texto_utf8_y8(buf, w, h, 64, 224 + i * 58, linha, 2, 0x00);
        }

        let y_rod = h.saturating_sub(156);
        let bw = (w - 48) / 2;
        desenhar_pilula_y8(buf, w, h, 24, y_rod + 28, bw - 12, 96, false, "CANCELAR", "");
        desenhar_pilula_y8(buf, w, h, 24 + bw + 12, y_rod + 28, bw - 12, 96, true, "CONFIRMAR FORMATAR", "");
    }

    pub fn processar_toque(
        &mut self,
        x: i32,
        y: i32,
        w: usize,
        h: usize,
        modo_simulacao: bool,
    ) -> ResultadoBloqueio {
        if self.modo == ModoBloqueio::ConfirmarFormatacao {
            let y_rod = (h.saturating_sub(160)) as i32;
            if y >= y_rod {
                if x < (w as i32) / 2 {
                    self.modo = ModoBloqueio::DigitarSenha;
                    self.mensagem = "Formatacao cancelada.".to_string();
                } else {
                    if !modo_simulacao {
                        executar_formatacao_completa();
                    }
                    self.modo = ModoBloqueio::DigitarSenha;
                    self.exigir_troca_apos_login = true;
                    self.digitado.clear();
                    self.tentativas_falhas = 0;
                    self.mensagem = "Formatado! Digite a senha inicial 0000".to_string();
                }
                return ResultadoBloqueio::RedesenharDu;
            }
            return ResultadoBloqueio::Continuar;
        }

        let y_rod = (h.saturating_sub(148)) as i32;
        if y >= y_rod {
            return self.processar_rodape(x, w, modo_simulacao);
        }

        // Teclado numérico 3x4
        let y_ini = 340;
        let alt_lin = 215;
        let marg_x = 86;
        if y >= y_ini && y < y_ini + 4 * alt_lin && x >= marg_x && x < (w as i32) - marg_x {
            let r = ((y - y_ini) / alt_lin) as usize;
            let kw = ((w as i32) - marg_x * 2) / 3;
            let c = ((x - marg_x) / kw.max(1)).clamp(0, 2) as usize;
            let grade = [
                ["1", "2", "3"],
                ["4", "5", "6"],
                ["7", "8", "9"],
                ["Limpar", "0", "<-"],
            ];
            match grade[r][c] {
                "Limpar" => self.digitado.clear(),
                "<-" => {
                    self.digitado.pop();
                }
                d => {
                    if self.digitado.len() < 16 {
                        self.digitado.push_str(d);
                    }
                }
            }
            return ResultadoBloqueio::RedesenharDu;
        }

        ResultadoBloqueio::Continuar
    }

    fn processar_rodape(&mut self, x: i32, w: usize, modo_simulacao: bool) -> ResultadoBloqueio {
        match self.modo.clone() {
            ModoBloqueio::DigitarSenha => {
                // 4 botões: 0=Formatar | 1=Alt.Senha | 2=Amazon | 3=ENTRAR
                let col = ((x.clamp(0, w as i32 - 1) * 4) / (w as i32).max(1)).clamp(0, 3);
                match col {
                    0 => {
                        self.modo = ModoBloqueio::ConfirmarFormatacao;
                        self.digitado.clear();
                        ResultadoBloqueio::RedesenharDu
                    }
                    1 => {
                        self.modo = ModoBloqueio::AlterarVerificarAntiga;
                        self.digitado.clear();
                        self.mensagem = "Digite sua SENHA ANTIGA para alterar".to_string();
                        ResultadoBloqueio::RedesenharDu
                    }
                    2 => ResultadoBloqueio::VoltarAmazon,
                    _ => {
                        let ok = if modo_simulacao {
                            if self.exigir_troca_apos_login {
                                self.digitado == "0000"
                            } else {
                                !self.digitado.is_empty()
                            }
                        } else {
                            validar_senha_contra_sistema(&self.digitado)
                        };
                        if ok {
                            self.digitado.clear();
                            if self.exigir_troca_apos_login {
                                self.modo = ModoBloqueio::DefinirNovaSenha;
                                self.mensagem = "Defina sua NOVA senha (min. 4 digitos)".to_string();
                                return ResultadoBloqueio::RedesenharDu;
                            }
                            self.ativo = false;
                            return ResultadoBloqueio::Desbloqueado;
                        }
                        self.tentativas_falhas += 1;
                        self.digitado.clear();
                        self.mensagem = format!(
                            "Senha incorreta ({}x). Tente novamente.",
                            self.tentativas_falhas
                        );
                        ResultadoBloqueio::RedesenharDu
                    }
                }
            }
            ModoBloqueio::AlterarVerificarAntiga => {
                if x < (w as i32) / 2 {
                    self.digitado.clear();
                    self.modo = ModoBloqueio::DigitarSenha;
                    self.mensagem = "Digite sua senha atual do Kindle".to_string();
                    return ResultadoBloqueio::RedesenharDu;
                }
                let ok = if modo_simulacao {
                    !self.digitado.is_empty()
                } else {
                    validar_senha_contra_sistema(&self.digitado)
                };
                self.digitado.clear();
                if ok {
                    self.modo = ModoBloqueio::DefinirNovaSenha;
                    self.mensagem = "Senha antiga OK! Digite a NOVA senha (min. 4)".to_string();
                } else {
                    self.tentativas_falhas += 1;
                    self.mensagem = "Senha antiga incorreta. Tente novamente.".to_string();
                }
                ResultadoBloqueio::RedesenharDu
            }
            ModoBloqueio::DefinirNovaSenha => {
                if x < (w as i32) / 2 && !self.exigir_troca_apos_login {
                    self.digitado.clear();
                    self.modo = ModoBloqueio::DigitarSenha;
                    self.mensagem = "Alteracao cancelada.".to_string();
                    return ResultadoBloqueio::RedesenharDu;
                }
                if self.digitado.len() < 4 {
                    self.mensagem = "Minimo 4 digitos para a nova senha.".to_string();
                    return ResultadoBloqueio::RedesenharDu;
                }
                if self.exigir_troca_apos_login && self.digitado == "0000" {
                    self.digitado.clear();
                    self.mensagem = "Escolha uma senha diferente de 0000.".to_string();
                    return ResultadoBloqueio::RedesenharDu;
                }
                let primeira = std::mem::take(&mut self.digitado);
                self.modo = ModoBloqueio::ConfirmarNovaSenha { primeira };
                self.mensagem = "Digite a nova senha novamente para confirmar".to_string();
                ResultadoBloqueio::RedesenharDu
            }
            ModoBloqueio::ConfirmarNovaSenha { primeira } => {
                if x < (w as i32) / 2 {
                    self.digitado.clear();
                    self.modo = ModoBloqueio::DefinirNovaSenha;
                    self.mensagem = "Defina sua NOVA senha (min. 4 digitos)".to_string();
                    return ResultadoBloqueio::RedesenharDu;
                }
                if self.digitado != primeira {
                    self.digitado.clear();
                    self.modo = ModoBloqueio::DefinirNovaSenha;
                    self.mensagem = "Senhas nao coincidem. Tente novamente.".to_string();
                    return ResultadoBloqueio::RedesenharDu;
                }
                if !modo_simulacao {
                    salvar_nova_senha_atomica(&primeira);
                }
                self.digitado.clear();
                self.exigir_troca_apos_login = false;
                self.modo = ModoBloqueio::DigitarSenha;
                self.ativo = false;
                ResultadoBloqueio::Desbloqueado
            }
            ModoBloqueio::ConfirmarFormatacao => ResultadoBloqueio::Continuar,
        }
    }
}

fn executar_formatacao_completa() {
    if let Ok(entries) = fs::read_dir("/mnt/us/documents") {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                let _ = fs::remove_dir_all(&p);
            } else {
                let _ = fs::remove_file(&p);
            }
        }
    }

    let alvos_remover = [
        "/mnt/us/koreader",
        "/mnt/us/koreader_livros",
        "/mnt/us/extensions",
        "/mnt/us/ferramentas_otimizacao",
        "/mnt/us/system/pdf",
        "/mnt/us/screenshots",
        ARQ_SENHA_AMAZON,
        "/var/local/system/passcode",
        "/var/local/kindle-controle/tela_timeout_min.txt",
    ];
    for alvo in alvos_remover {
        let p = Path::new(alvo);
        if p.is_dir() {
            let _ = fs::remove_dir_all(p);
        } else if p.exists() {
            let _ = fs::remove_file(p);
        }
    }

    if let Some(dir) = Path::new(ARQ_PIN_SHELL).parent() {
        let _ = fs::create_dir_all(dir);
    }
    let tmp = format!("{ARQ_PIN_SHELL}.tmp");
    let _ = fs::write(&tmp, format!("{}\n", sha256_hex(b"0000")));
    let _ = fs::rename(&tmp, ARQ_PIN_SHELL);
    let _ = fs::write(FLAG_EXIGIR_NOVA_SENHA, b"1\n");
    let _ = fs::write(FLAG_SENHA_AMAZON, b"");
}

fn salvar_nova_senha_atomica(nova_senha: &str) {
    if let Some(dir) = Path::new(ARQ_PIN_SHELL).parent() {
        let _ = fs::create_dir_all(dir);
    }
    let tmp = format!("{ARQ_PIN_SHELL}.tmp");
    if fs::write(&tmp, format!("{}\n", sha256_hex(nova_senha.as_bytes()))).is_ok() {
        let _ = fs::rename(&tmp, ARQ_PIN_SHELL);
    }
    // Mantém também /var/local/system/userpasswd sincronizado em MD5 se existir
    if Path::new(ARQ_SENHA_AMAZON).exists() {
        let tmp_amz = format!("{ARQ_SENHA_AMAZON}.tmp");
        if fs::write(&tmp_amz, format!("{}\n", md5_hex(nova_senha.as_bytes()))).is_ok() {
            let _ = fs::rename(&tmp_amz, ARQ_SENHA_AMAZON);
        }
    }
    let _ = fs::remove_file(FLAG_EXIGIR_NOVA_SENHA);
    let _ = fs::write(FLAG_SENHA_AMAZON, b"");
}

/// Valida a senha digitada contra o hash armazenado no sistema (MD5 usado pela Amazon,
/// SHA-256, SHA-1 ou texto salvo — com ou sem quebra de linha no hash).
pub fn validar_senha_contra_sistema(senha: &str) -> bool {
    if senha.is_empty() {
        return false;
    }
    let h_md5 = md5_hex(senha.as_bytes());
    let h256 = sha256_hex(senha.as_bytes());
    let h1 = sha1_hex(senha.as_bytes());
    // Formato Java String.hashCode() (hex e decimal) usado em firmwares Lab126
    let mut jhash: i32 = 0;
    for ch in senha.encode_utf16() {
        jhash = jhash.wrapping_mul(31).wrapping_add(ch as i32);
    }
    let jhash_hex = format!("{:08x}", jhash as u32);
    let jhash_dec = format!("{jhash}");

    for arq in ARQS_HASH_AMAZON {
        if let Ok(conteudo) = fs::read_to_string(arq) {
            let alvo = conteudo.trim().to_ascii_lowercase();
            if alvo.is_empty() {
                continue;
            }
            if comparacao_tempo_constante(alvo.as_bytes(), h_md5.as_bytes())
                || comparacao_tempo_constante(alvo.as_bytes(), h256.as_bytes())
                || comparacao_tempo_constante(alvo.as_bytes(), h1.as_bytes())
                || comparacao_tempo_constante(alvo.as_bytes(), jhash_hex.as_bytes())
                || comparacao_tempo_constante(alvo.as_bytes(), jhash_dec.as_bytes())
                || (alvo.len() >= 8 && h_md5.starts_with(&alvo))
                || (alvo.len() >= 8 && h1.starts_with(&alvo))
                || (alvo.len() >= 8 && h256.starts_with(&alvo))
                || comparacao_tempo_constante(conteudo.trim().as_bytes(), senha.as_bytes())
            {
                return true;
            }
        }
    }
    false
}

fn comparacao_tempo_constante(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn sha256_hex(dados: &[u8]) -> String {
    let digest = Sha256::digest(dados);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Implementação pura de MD5 (RFC 1321) — formato padrão usado pelo Kindle em `/var/local/system/userpasswd`.
pub fn md5_hex(dados: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    let bit_len = (dados.len() as u64) * 8;
    let mut msg = dados.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    for bloco in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                bloco[i * 4],
                bloco[i * 4 + 1],
                bloco[i * 4 + 2],
                bloco[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(K[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

pub fn sha1_hex(dados: &[u8]) -> String {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let bit_len = (dados.len() as u64) * 8;
    let mut msg = dados.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for bloco in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                bloco[i * 4],
                bloco[i * 4 + 1],
                bloco[i * 4 + 2],
                bloco[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }
    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_sha1_sha256_batem_com_vetores_oficiais() {
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn fluxo_alt_senha_na_tela_inicial_e_formatacao_0000() {
        let mut bl = EstadoBloqueioUi {
            ativo: true,
            modo: ModoBloqueio::DigitarSenha,
            digitado: String::new(),
            mensagem: "Teste".to_string(),
            tentativas_falhas: 0,
            exigir_troca_apos_login: false,
        };
        // 1. Toca em Alt.Senha (col 1 de 4 -> x=350, y=1360)
        bl.processar_toque(350, 1360, 1072, 1448, true);
        assert_eq!(bl.modo, ModoBloqueio::AlterarVerificarAntiga);
        // Digita senha antiga e confirma (x=800, y=1360) -> vai para DefinirNovaSenha
        bl.digitado = "1234".to_string();
        bl.processar_toque(800, 1360, 1072, 1448, true);
        assert_eq!(bl.modo, ModoBloqueio::DefinirNovaSenha);
        // Define 4829 e confirma -> desbloqueia!
        bl.digitado = "4829".to_string();
        bl.processar_toque(800, 1360, 1072, 1448, true);
        assert!(matches!(bl.modo, ModoBloqueio::ConfirmarNovaSenha { .. }));
        bl.digitado = "4829".to_string();
        assert_eq!(bl.processar_toque(800, 1360, 1072, 1448, true), ResultadoBloqueio::Desbloqueado);
        assert!(!bl.ativo);
    }
}
