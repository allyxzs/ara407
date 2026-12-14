//! Snapshot em JSON local e comparação entre duas medições.
//!
//! Um snapshot é um arquivo JSON comum, gravado onde o usuário mandar,
//! com a lista de arquivos e tamanhos de uma medição. Comparar dois
//! snapshots mostra o que cresceu, o que encolheu, o que nasceu e o que
//! sumiu — e marca como **regressão** o crescimento que passa do limiar:
//!
//! - arquivo existente que cresceu 512 bytes ou mais **e** 10% ou mais;
//! - arquivo novo de 4 KiB ou mais.
//!
//! Os limiares são constantes nomeadas, não números mágicos escondidos.

use crate::json::{analisar, Valor};
use crate::nucleo::{delta_pt, humano, inteiro_pt, numero_pt, Arquivo, Medicao};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Crescimento absoluto mínimo (bytes) para virar regressão.
pub const LIMIAR_REGRESSAO_BYTES: i64 = 512;
/// Crescimento percentual mínimo para virar regressão.
pub const LIMIAR_REGRESSAO_PERCENTUAL: f64 = 10.0;
/// Tamanho mínimo de arquivo novo para virar regressão.
pub const LIMIAR_NOVO_BYTES: u64 = 4096;

/// Converte uma medição no valor JSON do snapshot.
pub fn medicao_para_json(m: &Medicao) -> Valor {
    let arquivos: Vec<Valor> = m
        .arquivos
        .iter()
        .map(|a| {
            Valor::objeto(vec![
                ("caminho", Valor::texto(&a.caminho)),
                ("extensao", Valor::texto(&a.extensao)),
                ("tamanho", Valor::inteiro(a.tamanho)),
            ])
        })
        .collect();
    let por_extensao: Vec<Valor> = m
        .por_extensao()
        .iter()
        .map(|g| {
            Valor::objeto(vec![
                ("arquivos", Valor::inteiro(g.arquivos)),
                ("bytes", Valor::inteiro(g.bytes)),
                ("nome", Valor::texto(&g.nome)),
                ("percentual", Valor::Numero(arredondar(g.percentual))),
            ])
        })
        .collect();
    let por_diretorio: Vec<Valor> = m
        .por_diretorio()
        .iter()
        .map(|g| {
            Valor::objeto(vec![
                ("arquivos", Valor::inteiro(g.arquivos)),
                ("bytes", Valor::inteiro(g.bytes)),
                ("nome", Valor::texto(&g.nome)),
                ("percentual", Valor::Numero(arredondar(g.percentual))),
            ])
        })
        .collect();
    Valor::objeto(vec![
        ("arquivos", Valor::Lista(arquivos)),
        ("diretorios", Valor::inteiro(m.diretorios)),
        ("ferramenta", Valor::texto("ara407-folego")),
        ("nota_folego", Valor::Numero(arredondar(m.nota_folego()))),
        ("por_diretorio", Valor::Lista(por_diretorio)),
        ("por_extensao", Valor::Lista(por_extensao)),
        ("raiz", Valor::texto(&m.raiz)),
        ("total_arquivos", Valor::inteiro(m.total_arquivos())),
        ("total_bytes", Valor::inteiro(m.total_bytes)),
        ("versao", Valor::inteiro(crate::VERSAO_SNAPSHOT)),
    ])
}

fn arredondar(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Reconstrói uma medição a partir do JSON de um snapshot.
/// Aceita também um objeto solto com `arquivos` (formato da API).
pub fn medicao_de_json(v: &Valor) -> Result<Medicao, String> {
    let lista = v
        .get("arquivos")
        .and_then(|a| a.como_lista())
        .ok_or_else(|| "snapshot sem lista \"arquivos\"".to_string())?;
    let raiz = v
        .get("raiz")
        .and_then(|r| r.como_texto())
        .unwrap_or("(snapshot)")
        .to_string();
    let mut arquivos = Vec::new();
    for item in lista {
        let caminho = item
            .get("caminho")
            .and_then(|c| c.como_texto())
            .ok_or_else(|| "arquivo do snapshot sem \"caminho\"".to_string())?;
        let tamanho = item
            .get("tamanho")
            .and_then(|t| t.como_u64())
            .ok_or_else(|| format!("arquivo {} sem \"tamanho\" válido", caminho))?;
        arquivos.push(Arquivo::novo(caminho, tamanho));
    }
    Ok(Medicao::de_arquivos(&raiz, arquivos))
}

/// Grava o snapshot de uma medição em `destino` (JSON indentado).
pub fn gravar_snapshot(m: &Medicao, destino: &Path) -> Result<(), String> {
    let texto = medicao_para_json(m).para_texto_bonito();
    fs::write(destino, texto)
        .map_err(|e| format!("não consegui gravar {}: {}", destino.display(), e))
}

/// Lê um snapshot do disco.
pub fn ler_snapshot(origem: &Path) -> Result<Medicao, String> {
    let texto = fs::read_to_string(origem)
        .map_err(|e| format!("não consegui ler {}: {}", origem.display(), e))?;
    let valor = analisar(&texto)
        .map_err(|e| format!("{} não é um snapshot válido: {}", origem.display(), e))?;
    medicao_de_json(&valor)
        .map_err(|e| format!("{} não é um snapshot válido: {}", origem.display(), e))
}

/// Tipo de mudança de um arquivo entre duas medições.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoMudanca {
    Novo,
    Removido,
    Cresceu,
    Encolheu,
    Igual,
}

impl TipoMudanca {
    pub fn rotulo(&self) -> &'static str {
        match self {
            TipoMudanca::Novo => "novo",
            TipoMudanca::Removido => "removido",
            TipoMudanca::Cresceu => "cresceu",
            TipoMudanca::Encolheu => "encolheu",
            TipoMudanca::Igual => "igual",
        }
    }
}

/// Mudança de um arquivo específico.
#[derive(Debug, Clone, PartialEq)]
pub struct Mudanca {
    pub caminho: String,
    pub tipo: TipoMudanca,
    pub antes: u64,
    pub depois: u64,
    /// depois − antes, com sinal.
    pub delta: i64,
    /// Variação percentual; `None` para arquivo novo (base zero).
    pub percentual: Option<f64>,
    pub regressao: bool,
}

/// Resultado da comparação entre duas medições.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparacao {
    pub raiz_antes: String,
    pub raiz_depois: String,
    pub total_antes: u64,
    pub total_depois: u64,
    pub delta_total: i64,
    pub percentual_total: Option<f64>,
    pub mudancas: Vec<Mudanca>,
}

impl Comparacao {
    pub fn novos(&self) -> Vec<&Mudanca> {
        self.filtrar(TipoMudanca::Novo)
    }
    pub fn removidos(&self) -> Vec<&Mudanca> {
        self.filtrar(TipoMudanca::Removido)
    }
    pub fn crescidos(&self) -> Vec<&Mudanca> {
        self.filtrar(TipoMudanca::Cresceu)
    }
    pub fn encolhidos(&self) -> Vec<&Mudanca> {
        self.filtrar(TipoMudanca::Encolheu)
    }
    pub fn iguais(&self) -> Vec<&Mudanca> {
        self.filtrar(TipoMudanca::Igual)
    }
    pub fn regressoes(&self) -> Vec<&Mudanca> {
        self.mudancas.iter().filter(|m| m.regressao).collect()
    }
    fn filtrar(&self, tipo: TipoMudanca) -> Vec<&Mudanca> {
        self.mudancas.iter().filter(|m| m.tipo == tipo).collect()
    }
}

/// Compara `antes` com `depois`, arquivo a arquivo pelo caminho relativo.
pub fn comparar(antes: &Medicao, depois: &Medicao) -> Comparacao {
    let mapa_antes: BTreeMap<&str, u64> = antes
        .arquivos
        .iter()
        .map(|a| (a.caminho.as_str(), a.tamanho))
        .collect();
    let mapa_depois: BTreeMap<&str, u64> = depois
        .arquivos
        .iter()
        .map(|a| (a.caminho.as_str(), a.tamanho))
        .collect();
    let mut caminhos: Vec<&str> = mapa_antes.keys().chain(mapa_depois.keys()).copied().collect();
    caminhos.sort_unstable();
    caminhos.dedup();
    let mut mudancas = Vec::new();
    for caminho in caminhos {
        let a = mapa_antes.get(caminho).copied();
        let d = mapa_depois.get(caminho).copied();
        let (tipo, antes_bytes, depois_bytes) = match (a, d) {
            (None, Some(d)) => (TipoMudanca::Novo, 0, d),
            (Some(a), None) => (TipoMudanca::Removido, a, 0),
            (Some(a), Some(d)) if d > a => (TipoMudanca::Cresceu, a, d),
            (Some(a), Some(d)) if d < a => (TipoMudanca::Encolheu, a, d),
            (Some(a), Some(d)) => (TipoMudanca::Igual, a, d),
            (None, None) => unreachable!(),
        };
        let delta = depois_bytes as i64 - antes_bytes as i64;
        let percentual = if antes_bytes > 0 {
            Some(delta as f64 * 100.0 / antes_bytes as f64)
        } else {
            None
        };
        let regressao = match tipo {
            TipoMudanca::Novo => depois_bytes >= LIMIAR_NOVO_BYTES,
            TipoMudanca::Cresceu => {
                delta >= LIMIAR_REGRESSAO_BYTES
                    && percentual.unwrap_or(0.0) >= LIMIAR_REGRESSAO_PERCENTUAL
            }
            _ => false,
        };
        mudancas.push(Mudanca {
            caminho: caminho.to_string(),
            tipo,
            antes: antes_bytes,
            depois: depois_bytes,
            delta,
            percentual,
            regressao,
        });
    }
    // Maior variação absoluta primeiro; empate pelo caminho.
    mudancas.sort_by(|a, b| {
        b.delta
            .abs()
            .cmp(&a.delta.abs())
            .then_with(|| a.caminho.cmp(&b.caminho))
    });
    let delta_total = depois.total_bytes as i64 - antes.total_bytes as i64;
    Comparacao {
        raiz_antes: antes.raiz.clone(),
        raiz_depois: depois.raiz.clone(),
        total_antes: antes.total_bytes,
        total_depois: depois.total_bytes,
        delta_total,
        percentual_total: if antes.total_bytes > 0 {
            Some(delta_total as f64 * 100.0 / antes.total_bytes as f64)
        } else {
            None
        },
        mudancas,
    }
}

/// Comparação como valor JSON (formato da API).
pub fn comparacao_para_json(c: &Comparacao) -> Valor {
    let mudancas: Vec<Valor> = c
        .mudancas
        .iter()
        .map(|m| {
            Valor::objeto(vec![
                ("antes", Valor::inteiro(m.antes)),
                ("caminho", Valor::texto(&m.caminho)),
                ("delta", Valor::Numero(m.delta as f64)),
                ("depois", Valor::inteiro(m.depois)),
                (
                    "percentual",
                    m.percentual.map(|p| Valor::Numero(arredondar(p))).unwrap_or(Valor::Nulo),
                ),
                ("regressao", Valor::Bool(m.regressao)),
                ("tipo", Valor::texto(m.tipo.rotulo())),
            ])
        })
        .collect();
    Valor::objeto(vec![
        ("delta_total", Valor::Numero(c.delta_total as f64)),
        ("mudancas", Valor::Lista(mudancas)),
        (
            "percentual_total",
            c.percentual_total
                .map(|p| Valor::Numero(arredondar(p)))
                .unwrap_or(Valor::Nulo),
        ),
        ("raiz_antes", Valor::texto(&c.raiz_antes)),
        ("raiz_depois", Valor::texto(&c.raiz_depois)),
        ("regressoes", Valor::inteiro(c.regressoes().len() as u64)),
        ("total_antes", Valor::inteiro(c.total_antes)),
        ("total_depois", Valor::inteiro(c.total_depois)),
    ])
}

/// Relatório textual da comparação (usado por `compare` e `demo`).
pub fn relatorio_comparacao(c: &Comparacao) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "Comparação: {} → {}\n",
        c.raiz_antes, c.raiz_depois
    ));
    let pct = match c.percentual_total {
        Some(p) => format!(" ({}%)", numero_pt(p, 2)),
        None => String::new(),
    };
    s.push_str(&format!(
        "Total: {} → {} bytes ({} bytes{}, {} → {})\n",
        inteiro_pt(c.total_antes),
        inteiro_pt(c.total_depois),
        delta_pt(c.delta_total),
        pct,
        humano(c.total_antes),
        humano(c.total_depois)
    ));
    s.push_str(&format!(
        "Novos: {} · removidos: {} · cresceram: {} · encolheram: {} · iguais: {}\n",
        c.novos().len(),
        c.removidos().len(),
        c.crescidos().len(),
        c.encolhidos().len(),
        c.iguais().len()
    ));
    let regressoes = c.regressoes();
    if regressoes.is_empty() {
        s.push_str("Regressões: nenhuma.\n");
    } else {
        s.push_str(&format!("Regressões ({}):\n", regressoes.len()));
        for m in &regressoes {
            s.push_str(&format!("  ! {}\n", linha_mudanca(m)));
        }
    }
    s.push_str("\nMudanças, da maior variação para a menor:\n");
    for m in &c.mudancas {
        if m.tipo != TipoMudanca::Igual {
            s.push_str(&format!("  {}\n", linha_mudanca(m)));
        }
    }
    s
}

fn linha_mudanca(m: &Mudanca) -> String {
    let pct = match m.percentual {
        Some(p) => format!(", {}%", numero_pt(p, 2)),
        None => String::new(),
    };
    format!(
        "[{}] {}: {} → {} bytes ({}{}){}",
        m.tipo.rotulo(),
        m.caminho,
        inteiro_pt(m.antes),
        inteiro_pt(m.depois),
        delta_pt(m.delta),
        pct,
        if m.regressao { " — REGRESSÃO" } else { "" }
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    fn antes() -> Medicao {
        Medicao::de_arquivos(
            "antes",
            vec![
                Arquivo::novo("a.txt", 1000),
                Arquivo::novo("b.txt", 2000),
                Arquivo::novo("c.txt", 500),
                Arquivo::novo("d.txt", 100),
            ],
        )
    }

    fn depois() -> Medicao {
        Medicao::de_arquivos(
            "depois",
            vec![
                Arquivo::novo("a.txt", 2000), // +1000, +100% → regressão
                Arquivo::novo("b.txt", 1500), // encolheu
                Arquivo::novo("d.txt", 100),  // igual
                Arquivo::novo("e.bin", 8192), // novo grande → regressão
                Arquivo::novo("f.txt", 10),   // novo pequeno
            ],
        )
    }

    #[test]
    fn comparar_classifica_tudo() {
        let c = comparar(&antes(), &depois());
        assert_eq!(c.total_antes, 3600);
        assert_eq!(c.total_depois, 11802);
        assert_eq!(c.delta_total, 8202);
        assert_eq!(c.novos().len(), 2);
        assert_eq!(c.removidos().len(), 1);
        assert_eq!(c.crescidos().len(), 1);
        assert_eq!(c.encolhidos().len(), 1);
        assert_eq!(c.iguais().len(), 1);
        assert_eq!(c.regressoes().len(), 2);
        // Maior variação primeiro: e.bin (+8192).
        assert_eq!(c.mudancas[0].caminho, "e.bin");
        assert!(c.mudancas[0].percentual.is_none());
    }

    #[test]
    fn limiares_de_regressao() {
        // Cresceu muito em % mas pouco em bytes: não é regressão.
        let a = Medicao::de_arquivos("a", vec![Arquivo::novo("x", 100)]);
        let d = Medicao::de_arquivos("d", vec![Arquivo::novo("x", 300)]);
        assert!(comparar(&a, &d).regressoes().is_empty());
        // Cresceu muito em bytes mas pouco em %: não é regressão.
        let a = Medicao::de_arquivos("a", vec![Arquivo::novo("x", 1_000_000)]);
        let d = Medicao::de_arquivos("d", vec![Arquivo::novo("x", 1_050_000)]);
        assert!(comparar(&a, &d).regressoes().is_empty());
        // Novo exatamente no limiar: é regressão.
        let a = Medicao::de_arquivos("a", vec![]);
        let d = Medicao::de_arquivos("d", vec![Arquivo::novo("x", LIMIAR_NOVO_BYTES)]);
        assert_eq!(comparar(&a, &d).regressoes().len(), 1);
    }

    #[test]
    fn snapshot_ida_e_volta() {
        let m = antes();
        let json = medicao_para_json(&m);
        assert_eq!(json.get("versao").unwrap().como_u64(), Some(1));
        assert_eq!(json.get("total_bytes").unwrap().como_u64(), Some(3600));
        let lida = medicao_de_json(&json).unwrap();
        assert_eq!(lida.total_bytes, m.total_bytes);
        assert_eq!(lida.arquivos, m.arquivos);
        // E pelo texto serializado também.
        let texto = json.para_texto_bonito();
        let relida = medicao_de_json(&analisar(&texto).unwrap()).unwrap();
        assert_eq!(relida.arquivos.len(), 4);
    }

    #[test]
    fn snapshot_invalido_e_erro() {
        assert!(medicao_de_json(&Valor::objeto(vec![])).is_err());
        let sem_tamanho = analisar(r#"{"arquivos":[{"caminho":"a.txt"}]}"#).unwrap();
        assert!(medicao_de_json(&sem_tamanho).is_err());
    }

    #[test]
    fn gravar_e_ler_do_disco() {
        let destino = std::env::temp_dir().join(format!("ara407-snap-{}.json", std::process::id()));
        gravar_snapshot(&antes(), &destino).unwrap();
        let lida = ler_snapshot(&destino).unwrap();
        assert_eq!(lida.total_bytes, 3600);
        assert_eq!(lida.raiz, "antes");
        let _ = fs::remove_file(&destino);
        assert!(ler_snapshot(&destino).is_err());
    }

    #[test]
    fn relatorio_e_json_da_comparacao() {
        let c = comparar(&antes(), &depois());
        let texto = relatorio_comparacao(&c);
        assert!(texto.contains("3.600 → 11.802 bytes"));
        assert!(texto.contains("Regressões (2):"));
        assert!(texto.contains("[novo] e.bin"));
        let json = comparacao_para_json(&c);
        assert_eq!(json.get("regressoes").unwrap().como_u64(), Some(2));
        assert_eq!(json.get("delta_total").unwrap().como_f64(), Some(8202.0));
    }

    #[test]
    fn comparar_consigo_mesmo() {
        let c = comparar(&antes(), &antes());
        assert_eq!(c.delta_total, 0);
        assert_eq!(c.iguais().len(), 4);
        assert!(c.regressoes().is_empty());
        assert!(relatorio_comparacao(&c).contains("Regressões: nenhuma."));
    }
}
