//! Linha de comando do ARA 407 — Fôlego.
//!
//! Comandos: `demo`, `scan <pasta>`, `snapshot <pasta> <arquivo>`,
//! `compare <a.json> <b.json>`, `serve`, `grafico [arquivo]` e `help`.
//! Sem argumentos, mostra a demonstração.

use ara407::exemplo::texto_demo;
use ara407::grafico::grafico_svg;
use ara407::nucleo::{inteiro_pt, medir_pasta, relatorio};
use ara407::snapshot::{comparar, gravar_snapshot, ler_snapshot, relatorio_comparacao};
use std::path::Path;
use std::process::ExitCode;

const AJUDA: &str = "\
ARA 407 — Fôlego · Quanto ar o seu projeto respira

Medidor local de tamanho de pastas, em Rust só com a biblioteca padrão:
nenhuma crate externa, nenhuma rede. A interface web escuta apenas em
127.0.0.1:4070.

Uso: bin/ara407 <comando> [argumentos]

Comandos:
  demo                          demonstração com o exemplo embutido
                                (tamanhos fixos, saída determinística)
  scan <pasta>                  mede uma pasta: total, extensões,
                                diretórios, maiores arquivos, pontos quentes
  snapshot <pasta> <arquivo>    mede a pasta e grava um snapshot JSON local
  compare <a.json> <b.json>     compara dois snapshots e aponta regressões
  serve                         interface web em http://127.0.0.1:4070
  grafico [arquivo]             gera o grafico.svg (padrão: grafico.svg)
  help                          esta ajuda

Regressão é: arquivo que cresceu 512 bytes ou mais e 10% ou mais,
ou arquivo novo de 4 KiB ou mais. A varredura pula .git e não segue
links simbólicos.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let comando = args.first().map(|s| s.as_str()).unwrap_or("demo");
    let resultado = executar(comando, &args[1.min(args.len())..]);
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(mensagem) => {
            eprintln!("erro: {}", mensagem);
            ExitCode::FAILURE
        }
    }
}

fn executar(comando: &str, args: &[String]) -> Result<(), String> {
    match comando {
        "demo" => {
            print!("{}", texto_demo());
            Ok(())
        }
        "help" | "--help" | "-h" | "ajuda" => {
            print!("{}", AJUDA);
            Ok(())
        }
        "scan" => {
            let pasta = args
                .first()
                .ok_or_else(|| "uso: bin/ara407 scan <pasta>".to_string())?;
            let medicao = medir_pasta(Path::new(pasta))?;
            print!("{}", relatorio(&medicao));
            Ok(())
        }
        "snapshot" => {
            let pasta = args
                .first()
                .ok_or_else(|| "uso: bin/ara407 snapshot <pasta> <arquivo>".to_string())?;
            let destino = args
                .get(1)
                .ok_or_else(|| "uso: bin/ara407 snapshot <pasta> <arquivo>".to_string())?;
            let medicao = medir_pasta(Path::new(pasta))?;
            gravar_snapshot(&medicao, Path::new(destino))?;
            println!(
                "Snapshot gravado em {}: {} bytes em {} arquivo(s) de {}.",
                destino,
                inteiro_pt(medicao.total_bytes),
                medicao.total_arquivos(),
                pasta
            );
            Ok(())
        }
        "compare" => {
            let a = args
                .first()
                .ok_or_else(|| "uso: bin/ara407 compare <a.json> <b.json>".to_string())?;
            let b = args
                .get(1)
                .ok_or_else(|| "uso: bin/ara407 compare <a.json> <b.json>".to_string())?;
            let antes = ler_snapshot(Path::new(a))?;
            let depois = ler_snapshot(Path::new(b))?;
            print!("{}", relatorio_comparacao(&comparar(&antes, &depois)));
            Ok(())
        }
        "serve" => ara407::web::servir(),
        "grafico" => {
            let destino = args.first().map(|s| s.as_str()).unwrap_or("grafico.svg");
            let svg = grafico_svg(&ara407::exemplo::exemplo());
            std::fs::write(destino, &svg)
                .map_err(|e| format!("não consegui gravar {}: {}", destino, e))?;
            println!(
                "Gráfico gravado em {} ({} bytes).",
                destino,
                inteiro_pt(svg.len() as u64)
            );
            Ok(())
        }
        outro => Err(format!(
            "comando desconhecido: {}\n\n{}",
            outro, AJUDA
        )),
    }
}
