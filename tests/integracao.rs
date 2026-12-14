//! Testes de integração: exercitam o binário de verdade, como o usuário.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn binario() -> &'static str {
    env!("CARGO_BIN_EXE_ara407")
}

fn rodar(args: &[&str]) -> (bool, String) {
    let saida = Command::new(binario()).args(args).output().unwrap();
    let texto = format!(
        "{}{}",
        String::from_utf8_lossy(&saida.stdout),
        String::from_utf8_lossy(&saida.stderr)
    );
    (saida.status.success(), texto)
}

fn pasta_temporaria(nome: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("ara407-{}-{}", nome, std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    base
}

#[test]
fn demo_tem_as_ancoras() {
    let (ok, texto) = rodar(&["demo"]);
    assert!(ok);
    assert!(texto.contains("ARA 407 — Fôlego"));
    assert!(texto.contains("458.240 bytes (447,50 KiB)"));
    assert!(texto.contains("assets/demo.gif"));
    assert!(texto.contains("245.760"));
    assert!(texto.contains("Regressões (3):"));
    assert!(texto.contains("1.525.248"));
}

#[test]
fn demo_e_deterministica() {
    let (_, a) = rodar(&["demo"]);
    let (_, b) = rodar(&["demo"]);
    assert_eq!(a, b);
}

#[test]
fn help_lista_os_comandos() {
    let (ok, texto) = rodar(&["help"]);
    assert!(ok);
    for comando in ["demo", "scan", "snapshot", "compare", "serve", "grafico"] {
        assert!(texto.contains(comando), "help sem {}", comando);
    }
    assert!(texto.contains("127.0.0.1:4070"));
}

#[test]
fn comando_desconhecido_falha() {
    let (ok, texto) = rodar(&["explodir"]);
    assert!(!ok);
    assert!(texto.contains("comando desconhecido"));
}

#[test]
fn scan_snapshot_e_compare_de_ponta_a_ponta() {
    let base = pasta_temporaria("ponta-a-ponta");
    let projeto = base.join("projeto");
    fs::create_dir_all(projeto.join("src")).unwrap();
    fs::write(projeto.join("src/main.rs"), vec![b'x'; 1000]).unwrap();
    fs::write(projeto.join("README.md"), vec![b'y'; 500]).unwrap();

    let (ok, texto) = rodar(&["scan", projeto.to_str().unwrap()]);
    assert!(ok, "scan falhou: {}", texto);
    assert!(texto.contains("Total: 1.500 bytes"));
    assert!(texto.contains("src/main.rs"));

    let antes = base.join("antes.json");
    let (ok, texto) = rodar(&[
        "snapshot",
        projeto.to_str().unwrap(),
        antes.to_str().unwrap(),
    ]);
    assert!(ok, "snapshot falhou: {}", texto);
    let conteudo = fs::read_to_string(&antes).unwrap();
    assert!(conteudo.contains("\"total_bytes\": 1500"));
    assert!(conteudo.contains("\"ferramenta\": \"ara407-folego\""));

    // O projeto cresce: main.rs dobra e nasce um asset grande.
    fs::write(projeto.join("src/main.rs"), vec![b'x'; 2000]).unwrap();
    fs::create_dir_all(projeto.join("assets")).unwrap();
    fs::write(projeto.join("assets/foto.png"), vec![b'z'; 8192]).unwrap();
    let depois = base.join("depois.json");
    let (ok, _) = rodar(&[
        "snapshot",
        projeto.to_str().unwrap(),
        depois.to_str().unwrap(),
    ]);
    assert!(ok);

    let (ok, texto) = rodar(&[
        "compare",
        antes.to_str().unwrap(),
        depois.to_str().unwrap(),
    ]);
    assert!(ok, "compare falhou: {}", texto);
    assert!(texto.contains("1.500 → 10.692 bytes"));
    assert!(texto.contains("Regressões (2):"));
    assert!(texto.contains("assets/foto.png"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn scan_de_pasta_inexistente_falha() {
    let (ok, texto) = rodar(&["scan", "/nao/existe/ara407"]);
    assert!(!ok);
    assert!(texto.contains("pasta não encontrada"));
}

#[test]
fn grafico_gerado_confere() {
    let base = pasta_temporaria("grafico");
    let destino = base.join("grafico.svg");
    let (ok, _) = rodar(&["grafico", destino.to_str().unwrap()]);
    assert!(ok);
    let svg = fs::read_to_string(&destino).unwrap();
    assert!(svg.contains("ARA 407 — Fôlego"));
    assert!(svg.contains("458.240 bytes"));
    // Segunda geração: byte a byte igual.
    let destino2 = base.join("grafico2.svg");
    rodar(&["grafico", destino2.to_str().unwrap()]);
    assert_eq!(svg, fs::read_to_string(&destino2).unwrap());
    let _ = fs::remove_dir_all(&base);
}
