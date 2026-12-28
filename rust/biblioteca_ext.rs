//! Extensões offline da Biblioteca para o `Kindle Rust OS`:
//! - Persistência atômica de histórico (`ultimo_acesso_ts`, `lido`, `colecao`, `ultimo_livro`);
//! - Leitura automática do progresso `%` nos arquivos `.sdr/metadata.*.lua` do KOReader;
//! - Ordenação instantânea (`Recentes`, `A-Z`, `Formato`, `NaoLidos`, `Lidos`) e busca em RAM;
//! - Leitor ultraleve de marcações (`My Clippings.txt`).

use crate::indexador_rapido::EntradaLivroCatalogo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const ARQ_ESTADO_BIBLIOTECA: &str = "/var/local/kindle-controle/biblioteca_estado.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrdenacaoBiblioteca {
    Recentes,
    DataEnvio,
    Alfabetica,
    Formato,
    NaoLidos,
    Lidos,
}

impl OrdenacaoBiblioteca {
    pub fn proxima(self) -> Self {
        match self {
            Self::Recentes => Self::DataEnvio,
            Self::DataEnvio => Self::Alfabetica,
            Self::Alfabetica => Self::Formato,
            Self::Formato => Self::NaoLidos,
            Self::NaoLidos => Self::Lidos,
            Self::Lidos => Self::Recentes,
        }
    }

    /// Rótulo compacto (até 5 chars) para caber em escala 2 (24 px) legível no rodapé.
    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Recentes => "Rec.",
            Self::DataEnvio => "Data",
            Self::Alfabetica => "A-Z",
            Self::Formato => "Tipo",
            Self::NaoLidos => "NLido",
            Self::Lidos => "Lido",
        }
    }

    pub fn rotulo_completo(self) -> &'static str {
        match self {
            Self::Recentes => "Recentes",
            Self::DataEnvio => "Data de envio",
            Self::Alfabetica => "A-Z",
            Self::Formato => "Formato",
            Self::NaoLidos => "Nao lidos",
            Self::Lidos => "Lidos",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModoVisualizacao {
    Grade3x3,
    ListaCompacta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerfilDesempenho {
    UltraEconomico,
    Balanceado,
    Ultrarrapido,
}

impl Default for PerfilDesempenho {
    fn default() -> Self {
        Self::Balanceado
    }
}

impl PerfilDesempenho {
    pub fn proximo(self) -> Self {
        match self {
            Self::Balanceado => Self::Ultrarrapido,
            Self::Ultrarrapido => Self::UltraEconomico,
            Self::UltraEconomico => Self::Balanceado,
        }
    }

    pub fn rotulo(self) -> &'static str {
        match self {
            Self::UltraEconomico => "Ultra Economico",
            Self::Balanceado => "Balanceado",
            Self::Ultrarrapido => "Ultrarrapido",
        }
    }

    pub fn descricao(self) -> &'static str {
        match self {
            Self::UltraEconomico => "Ultra Economico: 396 MHz fixo, Auto-Dim 60s, Tela 5m.",
            Self::Balanceado => "Balanceado: 396-996 MHz ondemand, Auto-Dim 2m, Tela 10m.",
            Self::Ultrarrapido => "Ultrarrapido: 996 MHz maximo, resposta imediata.",
        }
    }

    pub fn auto_dim_segundos(self) -> u64 {
        match self {
            Self::UltraEconomico => 60,
            Self::Balanceado => 120,
            Self::Ultrarrapido => 300,
        }
    }

    pub fn poll_timeout_ms(self) -> i32 {
        match self {
            Self::UltraEconomico => 3000,
            Self::Balanceado => 1500,
            Self::Ultrarrapido => 1000,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MetaLivroUsuario {
    pub ultimo_acesso_ts: u64,
    pub lido: bool,
    pub colecao: Option<String>,
    #[serde(default)]
    pub ultima_pagina: Option<u32>,
    #[serde(default)]
    pub total_paginas: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EstadoBibliotecaPersistente {
    pub ultimo_livro: Option<String>,
    pub ordenacao: OrdenacaoBiblioteca,
    pub visualizacao: ModoVisualizacao,
    pub economia_extrema: bool,
    #[serde(default)]
    pub perfil_desempenho: PerfilDesempenho,
    pub refresh_cada_n: u32,
    pub livros: HashMap<String, MetaLivroUsuario>,
}

impl Default for EstadoBibliotecaPersistente {
    fn default() -> Self {
        Self {
            ultimo_livro: None,
            ordenacao: OrdenacaoBiblioteca::Recentes,
            visualizacao: ModoVisualizacao::Grade3x3,
            economia_extrema: false,
            perfil_desempenho: PerfilDesempenho::Balanceado,
            refresh_cada_n: 6,
            livros: HashMap::new(),
        }
    }
}

impl EstadoBibliotecaPersistente {
    pub fn carregar() -> Self {
        fs::read_to_string(ARQ_ESTADO_BIBLIOTECA)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn salvar_atomico(&self) {
        if let Some(dir) = Path::new(ARQ_ESTADO_BIBLIOTECA).parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = format!("{ARQ_ESTADO_BIBLIOTECA}.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, ARQ_ESTADO_BIBLIOTECA);
            }
        }
    }

    pub fn registrar_abertura(&mut self, nome_arquivo: &str) {
        let agora = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.ultimo_livro = Some(nome_arquivo.to_string());
        let entry = self.livros.entry(nome_arquivo.to_string()).or_default();
        entry.ultimo_acesso_ts = agora;
    }

    pub fn registrar_ultima_pagina(
        &mut self,
        nome_arquivo: &str,
        ultima_pagina: u32,
        total_paginas: Option<u32>,
    ) {
        let entry = self.livros.entry(nome_arquivo.to_string()).or_default();
        if ultima_pagina > 0 {
            entry.ultima_pagina = Some(ultima_pagina);
        }
        if let Some(tot) = total_paginas {
            if tot > 0 {
                entry.total_paginas = Some(tot);
            }
        }
    }

    pub fn alternar_lido(&mut self, nome_arquivo: &str) -> bool {
        let entry = self.livros.entry(nome_arquivo.to_string()).or_default();
        entry.lido = !entry.lido;
        entry.lido
    }

    pub fn ciclar_colecao(&mut self, nome_arquivo: &str) -> Option<String> {
        let opcoes = [None, Some("Estudos"), Some("Tecnologia"), Some("Leitura")];
        let entry = self.livros.entry(nome_arquivo.to_string()).or_default();
        let pos = opcoes
            .iter()
            .position(|o| o.map(str::to_string) == entry.colecao)
            .unwrap_or(0);
        entry.colecao = opcoes[(pos + 1) % opcoes.len()].map(str::to_string);
        entry.colecao.clone()
    }
}

/// Lê a porcentagem de leitura (0..100) salva pelo KOReader em `<livro>.sdr/metadata.*.lua`.
pub fn ler_progresso_koreader(dir_livros: &Path, nome_arquivo: &str) -> Option<u8> {
    let stem = Path::new(nome_arquivo).file_stem()?.to_str()?;
    let sdr = dir_livros.join(format!("{stem}.sdr"));
    if !sdr.is_dir() {
        return None;
    }
    let entries = fs::read_dir(&sdr).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
            if n.starts_with("metadata.") && n.ends_with(".lua") {
                if let Ok(txt) = fs::read_to_string(&p) {
                    if let Some(pct) = extrair_percent_finished_lua(&txt) {
                        return Some(pct);
                    }
                }
            }
        }
    }
    None
}

pub fn extrair_percent_finished_lua(lua: &str) -> Option<u8> {
    for linha in lua.lines() {
        if let Some(pos) = linha.find("[\"percent_finished\"]") {
            let resto = &linha[pos..];
            if let Some(eq) = resto.find('=') {
                let num_str = resto[eq + 1..].trim().trim_end_matches(',').trim();
                if let Ok(val) = num_str.parse::<f64>() {
                    return Some((val.clamp(0.0, 1.0) * 100.0).round() as u8);
                }
            }
        }
    }
    None
}

/// Extrai um campo inteiro Lua como `["last_page"] = 42,` ou `["doc_pages"] = 212,`.
pub fn extrair_u32_lua(lua: &str, chave: &str) -> Option<u32> {
    let padrao = format!("[\"{chave}\"]");
    for linha in lua.lines() {
        if let Some(pos) = linha.find(&padrao) {
            let resto = &linha[pos + padrao.len()..];
            if let Some(eq) = resto.find('=') {
                let num_str = resto[eq + 1..].trim().trim_end_matches(',').trim();
                if let Ok(val) = num_str.parse::<u32>() {
                    return Some(val);
                }
            }
        }
    }
    None
}

/// Lê `(ultima_pagina, total_paginas)` salvos pelo KOReader em `<livro>.sdr/metadata.*.lua`.
pub fn ler_ultima_pagina_koreader(dir_livros: &Path, nome_arquivo: &str) -> Option<(u32, Option<u32>)> {
    let stem = Path::new(nome_arquivo).file_stem()?.to_str()?;
    let sdr = dir_livros.join(format!("{stem}.sdr"));
    if !sdr.is_dir() {
        return None;
    }
    let entries = fs::read_dir(&sdr).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
            if n.starts_with("metadata.") && n.ends_with(".lua") {
                if let Ok(txt) = fs::read_to_string(&p) {
                    let pag = extrair_u32_lua(&txt, "last_page");
                    let tot = extrair_u32_lua(&txt, "doc_pages");
                    if let Some(p_num) = pag {
                        return Some((p_num, tot));
                    }
                }
            }
        }
    }
    None
}

/// Se o arquivo `.sdr/metadata.*.lua` existir sem `["last_page"]` (ou resetado para 1),
/// injeta a última página registrada pelo usuário para garantir retorno exato ao reabrir o livro.
pub fn sincronizar_ultima_pagina_no_sdr(dir_livros: &Path, nome_arquivo: &str, pagina: u32) {
    if pagina <= 1 {
        return;
    }
    let Some(stem) = Path::new(nome_arquivo).file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let sdr = dir_livros.join(format!("{stem}.sdr"));
    let Ok(entries) = fs::read_dir(&sdr) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let Some(n) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !(n.starts_with("metadata.") && n.ends_with(".lua")) {
            continue;
        }
        let Ok(txt) = fs::read_to_string(&p) else {
            continue;
        };
        let atual = extrair_u32_lua(&txt, "last_page");
        if atual == Some(pagina) || atual.unwrap_or(0) > 1 {
            continue;
        }
        let novo = if txt.contains("[\"last_page\"]") {
            let mut linhas: Vec<String> = Vec::new();
            for l in txt.lines() {
                if l.contains("[\"last_page\"]") {
                    linhas.push(format!("    [\"last_page\"] = {pagina},"));
                } else {
                    linhas.push(l.to_string());
                }
            }
            linhas.join("\n") + "\n"
        } else if let Some(pos_fim) = txt.rfind('}') {
            let mut s = String::with_capacity(txt.len() + 40);
            s.push_str(&txt[..pos_fim]);
            s.push_str(&format!("    [\"last_page\"] = {pagina},\n"));
            s.push_str(&txt[pos_fim..]);
            s
        } else {
            continue;
        };
        let tmp = p.with_extension("lua.tmp");
        if fs::write(&tmp, novo).is_ok() {
            let _ = fs::rename(&tmp, &p);
        }
    }
}

/// Aplica busca (case-insensitive) + filtro/ordenação sobre os livros em RAM (< 0,2 ms).
pub fn filtrar_e_ordenar_livros(
    todos: &[EntradaLivroCatalogo],
    estado: &EstadoBibliotecaPersistente,
    busca: &str,
) -> Vec<usize> {
    let q = crate::busca_ui::normalizar_pt_br(busca.trim());
    let mut indices: Vec<usize> = todos
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            if !q.is_empty() && !crate::busca_ui::normalizar_pt_br(&l.arquivo).contains(&q) {
                return false;
            }
            let lido = estado.livros.get(&l.arquivo).map(|m| m.lido).unwrap_or(false);
            match estado.ordenacao {
                OrdenacaoBiblioteca::NaoLidos => !lido,
                OrdenacaoBiblioteca::Lidos => lido,
                _ => true,
            }
        })
        .map(|(i, _)| i)
        .collect();

    match estado.ordenacao {
        OrdenacaoBiblioteca::Recentes => {
            indices.sort_by(|&a, &b| {
                let ta = estado.livros.get(&todos[a].arquivo).map(|m| m.ultimo_acesso_ts).unwrap_or(0);
                let tb = estado.livros.get(&todos[b].arquivo).map(|m| m.ultimo_acesso_ts).unwrap_or(0);
                tb.cmp(&ta)
                    .then_with(|| todos[a].arquivo.to_lowercase().cmp(&todos[b].arquivo.to_lowercase()))
            });
        }
        OrdenacaoBiblioteca::DataEnvio => {
            indices.sort_by(|&a, &b| {
                todos[b]
                    .modificado_ts
                    .cmp(&todos[a].modificado_ts)
                    .then_with(|| todos[a].arquivo.to_lowercase().cmp(&todos[b].arquivo.to_lowercase()))
            });
        }
        OrdenacaoBiblioteca::Formato => {
            indices.sort_by(|&a, &b| {
                todos[a]
                    .formato
                    .cmp(&todos[b].formato)
                    .then_with(|| todos[a].arquivo.to_lowercase().cmp(&todos[b].arquivo.to_lowercase()))
            });
        }
        _ => {
            indices.sort_by(|&a, &b| {
                todos[a].arquivo.to_lowercase().cmp(&todos[b].arquivo.to_lowercase())
            });
        }
    }
    indices
}

/// Carrega destaques de `My Clippings.txt` divididos em blocos curtos para leitura rápida.
pub fn carregar_destaques_clippings(dir_livros: &Path) -> Vec<String> {
    let arq = dir_livros.join("My Clippings.txt");
    let Ok(txt) = fs::read_to_string(arq) else {
        return vec!["Nenhum destaque encontrado em My Clippings.txt.".to_string()];
    };
    let mut saida = Vec::new();
    for bloco in txt.split("==========") {
        let limpo: Vec<&str> = bloco
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if limpo.is_empty() {
            continue;
        }
        let titulo = limpo[0];
        let texto = limpo.last().copied().unwrap_or("");
        if !texto.is_empty() && texto != titulo {
            saida.push(format!("{titulo} -> {texto}"));
        }
    }
    if saida.is_empty() {
        saida.push("My Clippings.txt esta vazio.".to_string());
    }
    saida.reverse(); // Mais recentes primeiro
    saida
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_progresso_lua_koreader_funciona() {
        let lua = "return {\n    [\"percent_finished\"] = 0.6425,\n    [\"last_page\"] = 87,\n    [\"doc_pages\"] = 200,\n}\n";
        assert_eq!(extrair_percent_finished_lua(lua), Some(64));
        assert_eq!(extrair_u32_lua(lua, "last_page"), Some(87));
        assert_eq!(extrair_u32_lua(lua, "doc_pages"), Some(200));
    }

    #[test]
    fn filtragem_e_ordenacao_recentes_e_busca() {
        let livros = vec![
            EntradaLivroCatalogo {
                arquivo: "Beta.pdf".into(),
                formato: "pdf".into(),
                tamanho_bytes: 100,
                paginas_estimadas: None,
                modificado_ts: 1000,
            },
            EntradaLivroCatalogo {
                arquivo: "Alfa.epub".into(),
                formato: "epub".into(),
                tamanho_bytes: 200,
                paginas_estimadas: None,
                modificado_ts: 2500,
            },
        ];
        let mut est = EstadoBibliotecaPersistente::default();
        est.livros.insert(
            "Beta.pdf".into(),
            MetaLivroUsuario {
                ultimo_acesso_ts: 999,
                lido: false,
                colecao: None,
                ultima_pagina: Some(42),
                total_paginas: Some(120),
            },
        );
        let ord = filtrar_e_ordenar_livros(&livros, &est, "");
        assert_eq!(ord, vec![0, 1]); // Beta primeiro por ser mais recente
        let busca = filtrar_e_ordenar_livros(&livros, &est, "alfa");
        assert_eq!(busca, vec![1]);
    }
}
