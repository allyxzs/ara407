//! Núcleo de medição: varredura de pasta, agregações e pontos quentes.
//!
//! A varredura é recursiva, não segue links simbólicos (para nunca entrar
//! em laço) e pula o diretório `.git`, que é histórico, não projeto.
//! Caminhos são guardados relativos à raiz medida, com `/` como separador,
//! para o snapshot ser comparável entre máquinas e sistemas.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Um arquivo medido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arquivo {
    /// Caminho relativo à raiz, com `/`.
    pub caminho: String,
    /// Tamanho em bytes.
    pub tamanho: u64,
    /// Extensão em minúsculas, sem ponto; vazia quando não há.
    pub extensao: String,
}

impl Arquivo {
    pub fn novo(caminho: &str, tamanho: u64) -> Self {
        Arquivo {
            caminho: caminho.to_string(),
            tamanho,
            extensao: extensao_de(caminho),
        }
    }

    /// Primeiro componente do caminho, ou `.` para arquivos da raiz.
    pub fn diretorio_topo(&self) -> String {
        match self.caminho.split_once('/') {
            Some((topo, _)) => topo.to_string(),
            None => ".".to_string(),
        }
    }
}

/// Extensão de um caminho: trecho após o último ponto do nome final.
/// Arquivos ocultos como `.gitignore` não têm extensão.
pub fn extensao_de(caminho: &str) -> String {
    let nome = caminho.rsplit('/').next().unwrap_or(caminho);
    if nome.starts_with('.') && nome.matches('.').count() == 1 {
        return String::new();
    }
    match nome.rfind('.') {
        Some(i) if i + 1 < nome.len() => nome[i + 1..].to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// Uma linha agregada (por extensão ou por diretório).
#[derive(Debug, Clone, PartialEq)]
pub struct Grupo {
    pub nome: String,
    pub arquivos: u64,
    pub bytes: u64,
    /// Participação no total, de 0 a 100.
    pub percentual: f64,
}

/// Um ponto quente: algo que merece atenção no tamanho do projeto.
#[derive(Debug, Clone, PartialEq)]
pub struct PontoQuente {
    pub rotulo: String,
    pub detalhe: String,
    pub bytes: u64,
    pub percentual: f64,
}

/// Resultado completo de uma medição.
#[derive(Debug, Clone, PartialEq)]
pub struct Medicao {
    /// Rótulo da raiz medida (caminho ou nome do exemplo).
    pub raiz: String,
    pub arquivos: Vec<Arquivo>,
    pub total_bytes: u64,
    pub diretorios: u64,
    pub ignorados: u64,
}

impl Medicao {
    /// Constrói uma medição a partir de uma lista pronta de arquivos
    /// (usado pelo exemplo embutido e pelos snapshots lidos do disco).
    pub fn de_arquivos(raiz: &str, mut arquivos: Vec<Arquivo>) -> Self {
        arquivos.sort_by(|a, b| a.caminho.cmp(&b.caminho));
        let total_bytes = arquivos.iter().map(|a| a.tamanho).sum();
        let mut dirs = std::collections::BTreeSet::new();
        for a in &arquivos {
            let partes: Vec<&str> = a.caminho.split('/').collect();
            for i in 1..partes.len() {
                dirs.insert(partes[..i].join("/"));
            }
        }
        Medicao {
            raiz: raiz.to_string(),
            diretorios: dirs.len() as u64,
            arquivos,
            total_bytes,
            ignorados: 0,
        }
    }

    pub fn total_arquivos(&self) -> u64 {
        self.arquivos.len() as u64
    }

    /// Tamanho médio por arquivo, em bytes (0 se não há arquivos).
    pub fn media_bytes(&self) -> f64 {
        if self.arquivos.is_empty() {
            0.0
        } else {
            self.total_bytes as f64 / self.arquivos.len() as f64
        }
    }

    /// Mediana dos tamanhos, em bytes.
    pub fn mediana_bytes(&self) -> f64 {
        if self.arquivos.is_empty() {
            return 0.0;
        }
        let mut tamanhos: Vec<u64> = self.arquivos.iter().map(|a| a.tamanho).collect();
        tamanhos.sort_unstable();
        let meio = tamanhos.len() / 2;
        if tamanhos.len() % 2 == 1 {
            tamanhos[meio] as f64
        } else {
            (tamanhos[meio - 1] as f64 + tamanhos[meio] as f64) / 2.0
        }
    }

    fn agrupar<F: Fn(&Arquivo) -> String>(&self, chave: F) -> Vec<Grupo> {
        let mut mapa: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for a in &self.arquivos {
            let entrada = mapa.entry(chave(a)).or_insert((0, 0));
            entrada.0 += 1;
            entrada.1 += a.tamanho;
        }
        let mut grupos: Vec<Grupo> = mapa
            .into_iter()
            .map(|(nome, (arquivos, bytes))| Grupo {
                percentual: percentual(bytes, self.total_bytes),
                nome,
                arquivos,
                bytes,
            })
            .collect();
        // Maior primeiro; empate desfeito pelo nome, para ser determinístico.
        grupos.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.nome.cmp(&b.nome)));
        grupos
    }

    /// Bytes e contagem por extensão, da maior para a menor.
    /// Arquivos sem extensão aparecem como `(sem extensão)`.
    pub fn por_extensao(&self) -> Vec<Grupo> {
        self.agrupar(|a| {
            if a.extensao.is_empty() {
                "(sem extensão)".to_string()
            } else {
                a.extensao.clone()
            }
        })
    }

    /// Bytes e contagem por diretório de topo (`.` é a própria raiz).
    pub fn por_diretorio(&self) -> Vec<Grupo> {
        self.agrupar(|a| a.diretorio_topo())
    }

    /// Os `n` maiores arquivos, do maior para o menor.
    pub fn maiores(&self, n: usize) -> Vec<Arquivo> {
        let mut ordenados = self.arquivos.clone();
        ordenados.sort_by(|a, b| {
            b.tamanho
                .cmp(&a.tamanho)
                .then_with(|| a.caminho.cmp(&b.caminho))
        });
        ordenados.truncate(n);
        ordenados
    }

    /// O maior arquivo, se houver algum.
    pub fn maior(&self) -> Option<&Arquivo> {
        self.arquivos
            .iter()
            .max_by(|a, b| a.tamanho.cmp(&b.tamanho).then_with(|| b.caminho.cmp(&a.caminho)))
    }

    /// Arquivos vazios (0 bytes), em ordem de caminho.
    pub fn vazios(&self) -> Vec<&Arquivo> {
        self.arquivos.iter().filter(|a| a.tamanho == 0).collect()
    }

    /// Pontos quentes segundo regras simples e explicáveis:
    ///
    /// - um arquivo sozinho com 25% ou mais do total;
    /// - uma extensão com 50% ou mais do total;
    /// - um diretório de topo com 60% ou mais do total;
    /// - qualquer arquivo de 10 MiB ou mais, mesmo em projeto grande.
    pub fn pontos_quentes(&self) -> Vec<PontoQuente> {
        let mut pontos = Vec::new();
        if self.total_bytes == 0 {
            return pontos;
        }
        for a in self.maiores(5) {
            let pct = percentual(a.tamanho, self.total_bytes);
            if pct >= 25.0 || a.tamanho >= 10 * 1024 * 1024 {
                pontos.push(PontoQuente {
                    rotulo: a.caminho.clone(),
                    detalhe: if pct >= 25.0 {
                        "arquivo sozinho ocupa um quarto ou mais do projeto".to_string()
                    } else {
                        "arquivo de 10 MiB ou mais".to_string()
                    },
                    bytes: a.tamanho,
                    percentual: pct,
                });
            }
        }
        for g in self.por_extensao() {
            if g.percentual >= 50.0 {
                pontos.push(PontoQuente {
                    rotulo: format!(".{}", g.nome),
                    detalhe: "extensão responde por metade ou mais do total".to_string(),
                    bytes: g.bytes,
                    percentual: g.percentual,
                });
            }
        }
        for g in self.por_diretorio() {
            if g.percentual >= 60.0 && g.nome != "." {
                pontos.push(PontoQuente {
                    rotulo: format!("{}/", g.nome),
                    detalhe: "diretório concentra 60% ou mais do total".to_string(),
                    bytes: g.bytes,
                    percentual: g.percentual,
                });
            }
        }
        pontos.sort_by(|a, b| {
            b.bytes
                .cmp(&a.bytes)
                .then_with(|| a.rotulo.cmp(&b.rotulo))
        });
        pontos
    }

    /// Nota de fôlego de 0 a 100: 100 é projeto leve e bem distribuído.
    /// Desconta concentração (maior arquivo) e peso absoluto (log do total).
    pub fn nota_folego(&self) -> f64 {
        if self.total_bytes == 0 {
            return 100.0;
        }
        let concentracao = self
            .maior()
            .map(|a| percentual(a.tamanho, self.total_bytes))
            .unwrap_or(0.0);
        // 1 MiB ≈ desconto 0; 1 GiB ≈ desconto 45 (escala logarítmica).
        let peso = ((self.total_bytes as f64).log2() - 20.0).max(0.0) * 4.5;
        let nota = 100.0 - concentracao * 0.6 - peso.min(45.0);
        nota.clamp(0.0, 100.0)
    }

    /// Faixa textual da nota de fôlego.
    pub fn faixa_folego(&self) -> &'static str {
        faixa_da_nota(self.nota_folego())
    }
}

/// Faixa textual para uma nota de 0 a 100.
pub fn faixa_da_nota(nota: f64) -> &'static str {
    if nota >= 85.0 {
        "fôlego largo"
    } else if nota >= 65.0 {
        "respirando bem"
    } else if nota >= 45.0 {
        "respiração curta"
    } else if nota >= 25.0 {
        "ofegante"
    } else {
        "sem ar"
    }
}

/// Percentual de `parte` em `total` (0 quando o total é 0).
pub fn percentual(parte: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        parte as f64 * 100.0 / total as f64
    }
}

/// Formata bytes de forma humana, em base 1024, com vírgula decimal pt-BR.
pub fn humano(bytes: u64) -> String {
    const UNIDADES: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes < 1024 {
        return format!("{} B", bytes);
    }
    let mut valor = bytes as f64;
    let mut unidade = 0usize;
    while valor >= 1024.0 && unidade < UNIDADES.len() - 1 {
        valor /= 1024.0;
        unidade += 1;
    }
    format!("{} {}", numero_pt(valor, 2), UNIDADES[unidade])
}

/// Número com vírgula decimal e ponto de milhar, no padrão pt-BR.
pub fn numero_pt(valor: f64, casas: usize) -> String {
    let texto = format!("{:.*}", casas, valor);
    let (inteiro, fracao) = match texto.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (texto.clone(), None),
    };
    let sinal = if inteiro.starts_with('-') { "-" } else { "" };
    let digitos = inteiro.trim_start_matches('-');
    let mut agrupado = String::new();
    for (i, c) in digitos.chars().enumerate() {
        if i > 0 && (digitos.len() - i) % 3 == 0 {
            agrupado.push('.');
        }
        agrupado.push(c);
    }
    match fracao {
        Some(f) if casas > 0 => format!("{}{},{}", sinal, agrupado, f),
        _ => format!("{}{}", sinal, agrupado),
    }
}

/// Inteiro com ponto de milhar pt-BR (ex.: 458.240).
pub fn inteiro_pt(valor: u64) -> String {
    numero_pt(valor as f64, 0)
}

/// Inteiro com sinal e ponto de milhar (ex.: +49.152, -32.768, 0).
pub fn delta_pt(valor: i64) -> String {
    if valor > 0 {
        format!("+{}", inteiro_pt(valor as u64))
    } else if valor < 0 {
        format!("-{}", inteiro_pt(valor.unsigned_abs()))
    } else {
        "0".to_string()
    }
}

/// Mede uma pasta de verdade, recursivamente.
///
/// Erros: caminho inexistente ou que não é diretório devolvem `Err` com
/// mensagem em português. Entradas ilegíveis no meio da varredura são
/// contadas em `ignorados` em vez de abortar a medição inteira.
pub fn medir_pasta(raiz: &Path) -> Result<Medicao, String> {
    let meta = fs::metadata(raiz)
        .map_err(|_| format!("pasta não encontrada: {}", raiz.display()))?;
    if !meta.is_dir() {
        return Err(format!("não é uma pasta: {}", raiz.display()));
    }
    let mut arquivos = Vec::new();
    let mut diretorios = 0u64;
    let mut ignorados = 0u64;
    // Pilha explícita: sem recursão, sem estourar em árvores profundas.
    let mut pilha: Vec<PathBuf> = vec![raiz.to_path_buf()];
    while let Some(dir) = pilha.pop() {
        let entradas = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => {
                ignorados += 1;
                continue;
            }
        };
        let mut lista: Vec<PathBuf> = Vec::new();
        for entrada in entradas {
            match entrada {
                Ok(e) => lista.push(e.path()),
                Err(_) => ignorados += 1,
            }
        }
        lista.sort();
        for caminho in lista {
            let nome = caminho
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            // symlink_metadata não segue o link: link nunca é atravessado.
            let meta = match fs::symlink_metadata(&caminho) {
                Ok(m) => m,
                Err(_) => {
                    ignorados += 1;
                    continue;
                }
            };
            let tipo = meta.file_type();
            if tipo.is_symlink() {
                ignorados += 1;
            } else if tipo.is_dir() {
                if nome == ".git" {
                    ignorados += 1;
                } else {
                    diretorios += 1;
                    pilha.push(caminho);
                }
            } else if tipo.is_file() {
                let relativo = caminho
                    .strip_prefix(raiz)
                    .unwrap_or(&caminho)
                    .to_string_lossy()
                    .replace('\\', "/");
                arquivos.push(Arquivo::novo(&relativo, meta.len()));
            } else {
                ignorados += 1;
            }
        }
    }
    arquivos.sort_by(|a, b| a.caminho.cmp(&b.caminho));
    let total_bytes = arquivos.iter().map(|a| a.tamanho).sum();
    Ok(Medicao {
        raiz: raiz.to_string_lossy().to_string(),
        arquivos,
        total_bytes,
        diretorios,
        ignorados,
    })
}

/// Relatório textual completo de uma medição (usado por `scan` e `demo`).
pub fn relatorio(m: &Medicao) -> String {
    let mut s = String::new();
    s.push_str(&format!("Medição de {}\n", m.raiz));
    s.push_str(&format!(
        "Total: {} bytes ({}) em {} arquivo(s), {} diretório(s)",
        inteiro_pt(m.total_bytes),
        humano(m.total_bytes),
        m.total_arquivos(),
        m.diretorios
    ));
    if m.ignorados > 0 {
        s.push_str(&format!(", {} item(ns) ignorado(s)", m.ignorados));
    }
    s.push('\n');
    s.push_str(&format!(
        "Média por arquivo: {} bytes · mediana: {} bytes\n",
        numero_pt(m.media_bytes(), 1),
        numero_pt(m.mediana_bytes(), 1)
    ));
    s.push_str(&format!(
        "Nota de fôlego: {}/100 ({})\n",
        numero_pt(m.nota_folego(), 1),
        m.faixa_folego()
    ));
    if let Some(maior) = m.maior() {
        s.push_str(&format!(
            "Maior arquivo: {} — {} bytes ({}, {}% do total)\n",
            maior.caminho,
            inteiro_pt(maior.tamanho),
            humano(maior.tamanho),
            numero_pt(percentual(maior.tamanho, m.total_bytes), 2)
        ));
    }
    s.push_str("\nPor extensão:\n");
    for g in m.por_extensao() {
        s.push_str(&format!(
            "  {:<16} {:>12} bytes  {:>6}%  ({} arquivo(s))\n",
            g.nome,
            inteiro_pt(g.bytes),
            numero_pt(g.percentual, 2),
            g.arquivos
        ));
    }
    s.push_str("\nPor diretório de topo:\n");
    for g in m.por_diretorio() {
        s.push_str(&format!(
            "  {:<16} {:>12} bytes  {:>6}%  ({} arquivo(s))\n",
            g.nome,
            inteiro_pt(g.bytes),
            numero_pt(g.percentual, 2),
            g.arquivos
        ));
    }
    s.push_str("\nMaiores arquivos:\n");
    for (i, a) in m.maiores(10).iter().enumerate() {
        s.push_str(&format!(
            "  {:>2}. {:<40} {:>12} bytes  ({}%)\n",
            i + 1,
            a.caminho,
            inteiro_pt(a.tamanho),
            numero_pt(percentual(a.tamanho, m.total_bytes), 2)
        ));
    }
    let pontos = m.pontos_quentes();
    if pontos.is_empty() {
        s.push_str("\nPontos quentes: nenhum.\n");
    } else {
        s.push_str("\nPontos quentes:\n");
        for p in &pontos {
            s.push_str(&format!(
                "  ! {} — {} bytes ({}%): {}\n",
                p.rotulo,
                inteiro_pt(p.bytes),
                numero_pt(p.percentual, 2),
                p.detalhe
            ));
        }
    }
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    fn medicao_exemplo() -> Medicao {
        Medicao::de_arquivos(
            "teste",
            vec![
                Arquivo::novo("src/main.rs", 1000),
                Arquivo::novo("src/lib.rs", 500),
                Arquivo::novo("assets/foto.png", 3000),
                Arquivo::novo("README.md", 500),
            ],
        )
    }

    #[test]
    fn extensoes() {
        assert_eq!(extensao_de("src/main.rs"), "rs");
        assert_eq!(extensao_de("foto.PNG"), "png");
        assert_eq!(extensao_de(".gitignore"), "");
        assert_eq!(extensao_de("Makefile"), "");
        assert_eq!(extensao_de("arquivo.tar.gz"), "gz");
        assert_eq!(extensao_de("pasta.com.ponto/arquivo"), "");
    }

    #[test]
    fn diretorio_topo() {
        assert_eq!(Arquivo::novo("a/b/c.txt", 1).diretorio_topo(), "a");
        assert_eq!(Arquivo::novo("solto.txt", 1).diretorio_topo(), ".");
    }

    #[test]
    fn totais_e_agregacoes() {
        let m = medicao_exemplo();
        assert_eq!(m.total_bytes, 5000);
        assert_eq!(m.total_arquivos(), 4);
        assert_eq!(m.diretorios, 2);
        let ext = m.por_extensao();
        assert_eq!(ext[0].nome, "png");
        assert_eq!(ext[0].bytes, 3000);
        assert!((ext[0].percentual - 60.0).abs() < 1e-9);
        assert_eq!(ext[1].nome, "rs");
        assert_eq!(ext[1].arquivos, 2);
        let dirs = m.por_diretorio();
        assert_eq!(dirs[0].nome, "assets");
        assert_eq!(dirs[1].nome, "src");
        assert_eq!(dirs[2].nome, ".");
    }

    #[test]
    fn maiores_e_maior() {
        let m = medicao_exemplo();
        let maiores = m.maiores(2);
        assert_eq!(maiores.len(), 2);
        assert_eq!(maiores[0].caminho, "assets/foto.png");
        assert_eq!(m.maior().unwrap().tamanho, 3000);
        assert_eq!(m.maiores(99).len(), 4);
    }

    #[test]
    fn media_e_mediana() {
        let m = medicao_exemplo();
        assert!((m.media_bytes() - 1250.0).abs() < 1e-9);
        assert!((m.mediana_bytes() - 750.0).abs() < 1e-9);
        let vazia = Medicao::de_arquivos("vazia", vec![]);
        assert_eq!(vazia.media_bytes(), 0.0);
        assert_eq!(vazia.mediana_bytes(), 0.0);
        assert!(vazia.maior().is_none());
    }

    #[test]
    fn pontos_quentes_detectam_concentracao() {
        let m = medicao_exemplo();
        let pontos = m.pontos_quentes();
        // foto.png = 60% (>=25), .png = 60% (>=50), assets/ = 60% (>=60).
        assert_eq!(pontos.len(), 3);
        assert!(pontos.iter().any(|p| p.rotulo == "assets/foto.png"));
        assert!(pontos.iter().any(|p| p.rotulo == ".png"));
        assert!(pontos.iter().any(|p| p.rotulo == "assets/"));
    }

    #[test]
    fn projeto_distribuido_sem_pontos_quentes() {
        let extensoes = ["rs", "md", "toml", "svg", "txt"];
        let arquivos: Vec<Arquivo> = (0..20)
            .map(|i| {
                Arquivo::novo(
                    &format!("mod{}/f{}.{}", i % 5, i, extensoes[i % 5]),
                    100,
                )
            })
            .collect();
        let m = Medicao::de_arquivos("leve", arquivos);
        assert!(m.pontos_quentes().is_empty());
        assert!(m.nota_folego() > 90.0);
    }

    #[test]
    fn nota_e_faixas() {
        assert_eq!(faixa_da_nota(100.0), "fôlego largo");
        assert_eq!(faixa_da_nota(70.0), "respirando bem");
        assert_eq!(faixa_da_nota(50.0), "respiração curta");
        assert_eq!(faixa_da_nota(30.0), "ofegante");
        assert_eq!(faixa_da_nota(10.0), "sem ar");
        let vazia = Medicao::de_arquivos("vazia", vec![]);
        assert_eq!(vazia.nota_folego(), 100.0);
    }

    #[test]
    fn formatacao_humana_e_pt() {
        assert_eq!(humano(0), "0 B");
        assert_eq!(humano(512), "512 B");
        assert_eq!(humano(1024), "1,00 KiB");
        assert_eq!(humano(458240), "447,50 KiB");
        assert_eq!(humano(1048576), "1,00 MiB");
        assert_eq!(inteiro_pt(458240), "458.240");
        assert_eq!(inteiro_pt(1000), "1.000");
        assert_eq!(inteiro_pt(42), "42");
        assert_eq!(delta_pt(49152), "+49.152");
        assert_eq!(delta_pt(-32768), "-32.768");
        assert_eq!(delta_pt(0), "0");
        assert_eq!(numero_pt(53.63128491620112, 2), "53,63");
    }

    #[test]
    fn percentual_com_total_zero() {
        assert_eq!(percentual(10, 0), 0.0);
        assert!((percentual(1, 4) - 25.0).abs() < 1e-9);
    }

    #[test]
    fn medir_pasta_real_e_erros() {
        let base = std::env::temp_dir().join(format!("ara407-teste-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("sub")).unwrap();
        fs::write(base.join("a.txt"), vec![b'x'; 100]).unwrap();
        fs::write(base.join("sub/b.txt"), vec![b'y'; 50]).unwrap();
        fs::create_dir_all(base.join(".git")).unwrap();
        fs::write(base.join(".git/objeto"), vec![b'z'; 999]).unwrap();
        let m = medir_pasta(&base).unwrap();
        assert_eq!(m.total_bytes, 150);
        assert_eq!(m.total_arquivos(), 2);
        assert_eq!(m.diretorios, 1);
        assert_eq!(m.ignorados, 1);
        assert!(medir_pasta(&base.join("nao-existe")).is_err());
        assert!(medir_pasta(&base.join("a.txt")).is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn relatorio_contem_ancoras() {
        let texto = relatorio(&medicao_exemplo());
        assert!(texto.contains("Total: 5.000 bytes"));
        assert!(texto.contains("assets/foto.png"));
        assert!(texto.contains("Pontos quentes:"));
        assert!(texto.contains("Nota de fôlego:"));
    }
}
