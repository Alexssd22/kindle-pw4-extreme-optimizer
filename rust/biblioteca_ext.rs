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
    Alfabetica,
    Formato,
    NaoLidos,
    Lidos,
}

impl OrdenacaoBiblioteca {
    pub fn proxima(self) -> Self {
        match self {
            Self::Recentes => Self::Alfabetica,
            Self::Alfabetica => Self::Formato,
            Self::Formato => Self::NaoLidos,
            Self::NaoLidos => Self::Lidos,
            Self::Lidos => Self::Recentes,
        }
    }

    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Recentes => "Recentes",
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MetaLivroUsuario {
    pub ultimo_acesso_ts: u64,
    pub lido: bool,
    pub colecao: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EstadoBibliotecaPersistente {
    pub ultimo_livro: Option<String>,
    pub ordenacao: OrdenacaoBiblioteca,
    pub visualizacao: ModoVisualizacao,
    pub economia_extrema: bool,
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

/// Aplica busca (case-insensitive) + filtro/ordenação sobre os livros em RAM (< 0,2 ms).
pub fn filtrar_e_ordenar_livros(
    todos: &[EntradaLivroCatalogo],
    estado: &EstadoBibliotecaPersistente,
    busca: &str,
) -> Vec<usize> {
    let q = busca.trim().to_ascii_lowercase();
    let mut indices: Vec<usize> = todos
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            if !q.is_empty() && !l.arquivo.to_ascii_lowercase().contains(&q) {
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
        let lua = "return {\n    [\"percent_finished\"] = 0.6425,\n}\n";
        assert_eq!(extrair_percent_finished_lua(lua), Some(64));
    }

    #[test]
    fn filtragem_e_ordenacao_recentes_e_busca() {
        let livros = vec![
            EntradaLivroCatalogo {
                arquivo: "Beta.pdf".into(),
                formato: "pdf".into(),
                tamanho_bytes: 100,
                paginas_estimadas: None,
            },
            EntradaLivroCatalogo {
                arquivo: "Alfa.epub".into(),
                formato: "epub".into(),
                tamanho_bytes: 200,
                paginas_estimadas: None,
            },
        ];
        let mut est = EstadoBibliotecaPersistente::default();
        est.livros.insert(
            "Beta.pdf".into(),
            MetaLivroUsuario {
                ultimo_acesso_ts: 999,
                lido: false,
                colecao: None,
            },
        );
        let ord = filtrar_e_ordenar_livros(&livros, &est, "");
        assert_eq!(ord, vec![0, 1]); // Beta primeiro por ser mais recente
        let busca = filtrar_e_ordenar_livros(&livros, &est, "alfa");
        assert_eq!(busca, vec![1]);
    }
}
