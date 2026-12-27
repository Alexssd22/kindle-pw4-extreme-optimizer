//! Indexador ultraleve de biblioteca em Rust para Kindle PW4.
//! Lê apenas cabeçalho/trailer dos arquivos (máximo 32 KiB por arquivo) sem jamais
//! carregar PDFs de 70 MB na RAM, substituindo o custo do indexador Java (`cvm`).

use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::{Instant, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntradaLivroCatalogo {
    pub arquivo: String,
    pub formato: String,
    pub tamanho_bytes: u64,
    pub paginas_estimadas: Option<u32>,
    #[serde(default)]
    pub modificado_ts: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogoRapido {
    pub diretorio: String,
    pub total_livros: usize,
    pub tamanho_total_bytes: u64,
    pub tempo_ms: f64,
    pub livros: Vec<EntradaLivroCatalogo>,
}

/// Extrai contagem aproximada de páginas de um PDF lendo apenas os últimos 32 KiB + primeiros 8 KiB
/// (procura `/Count N` na árvore de páginas sem fazer parse do arquivo inteiro).
fn estimar_paginas_pdf_rapido(caminho: &Path, tam: u64) -> Option<u32> {
    let mut f = File::open(caminho).ok()?;
    let mut buf = Vec::with_capacity(40960);

    // Lê primeiros 8 KiB
    let n_ini = tam.min(8192) as usize;
    buf.resize(n_ini, 0);
    let _ = f.read_exact(&mut buf);

    // Lê últimos 32 KiB (onde fica /Root e /Pages /Count na maioria dos PDFs)
    if tam > 8192 {
        let off = tam.saturating_sub(32768);
        if f.seek(SeekFrom::Start(off)).is_ok() {
            let mut tail = Vec::with_capacity(32768);
            let _ = f.take(32768).read_to_end(&mut tail);
            buf.extend_from_slice(&tail);
        }
    }

    let mut maior_count: Option<u32> = None;
    let alvo = b"/Count";
    let mut i = 0;
    while i + alvo.len() + 2 < buf.len() {
        if &buf[i..i + alvo.len()] == alvo {
            let mut j = i + alvo.len();
            while j < buf.len() && matches!(buf[j], b' ' | b'\t' | b'\r' | b'\n') {
                j += 1;
            }
            let start = j;
            while j < buf.len() && buf[j].is_ascii_digit() {
                j += 1;
            }
            if j > start {
                if let Ok(s) = std::str::from_utf8(&buf[start..j]) {
                    if let Ok(val) = s.parse::<u32>() {
                        if val > 0 && val < 50_000 {
                            maior_count = Some(maior_count.map_or(val, |m| m.max(val)));
                        }
                    }
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    maior_count
}

/// Varre o diretório de livros sem alocar o conteúdo dos arquivos na RAM.
pub fn indexar_biblioteca_rapida(dir: &Path) -> Result<CatalogoRapido, String> {
    let t0 = Instant::now();
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("Falha ao ler diretório '{}': {e}", dir.display()))?;

    let mut livros = Vec::new();
    let mut tamanho_total = 0u64;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "pdf" | "epub" | "txt" | "mobi" | "azw3") {
            continue;
        }
        let nome = match path.file_name().and_then(|n| n.to_str()) {
            Some(n) => n.to_string(),
            None => continue,
        };
        if nome.starts_with('.') || nome.eq_ignore_ascii_case("My Clippings.txt") {
            continue;
        }
        let meta_fs = entry.metadata().ok();
        let tam = meta_fs.as_ref().map(|m| m.len()).unwrap_or(0);
        let modificado_ts = meta_fs
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        tamanho_total += tam;
        let pags = if ext == "pdf" {
            estimar_paginas_pdf_rapido(&path, tam)
        } else {
            None
        };
        livros.push(EntradaLivroCatalogo {
            arquivo: nome,
            formato: ext,
            tamanho_bytes: tam,
            paginas_estimadas: pags,
            modificado_ts,
        });
    }

    livros.sort_by(|a, b| a.arquivo.to_lowercase().cmp(&b.arquivo.to_lowercase()));
    let tempo_ms = t0.elapsed().as_secs_f64() * 1000.0;

    Ok(CatalogoRapido {
        diretorio: dir.display().to_string(),
        total_livros: livros.len(),
        tamanho_total_bytes: tamanho_total,
        tempo_ms,
        livros,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexa_diretorio_temporario_com_pdf_minimo() {
        let tmp = std::env::temp_dir().join("teste_idx_kindle_fb");
        let _ = fs::create_dir_all(&tmp);
        let pdf = tmp.join("exemplo.pdf");
        fs::write(&pdf, b"%PDF-1.4\n1 0 obj << /Type /Pages /Count 42 >> endobj\n%%EOF").unwrap();
        let cat = indexar_biblioteca_rapida(&tmp).unwrap();
        assert_eq!(cat.total_livros, 1);
        assert_eq!(cat.livros[0].paginas_estimadas, Some(42));
        let _ = fs::remove_dir_all(&tmp);
    }
}
