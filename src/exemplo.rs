//! Exemplo embutido de tamanhos conhecidos e fixos.
//!
//! A demonstração (`demo`), a interface web e o gráfico usam esta mesma
//! medição sintética, então os números são sempre os mesmos em qualquer
//! máquina: total de 458.240 bytes (447,50 KiB), maior arquivo
//! `assets/demo.gif` com 245.760 bytes (53,63% do total).
//!
//! A segunda medição (`exemplo_depois`) simula o mês seguinte: o GIF
//! cresceu 20%, o README cresceu 25%, nasceu um vídeo de 1 MiB e a
//! tabela CSV foi removida — três regressões para a comparação apontar.

use crate::nucleo::{Arquivo, Medicao};

/// Arquivos do exemplo, com tamanhos redondos de propósito.
pub const ARQUIVOS_EXEMPLO: &[(&str, u64)] = &[
    ("Cargo.toml", 512),
    ("README.md", 8192),
    ("assets/demo.gif", 245760),
    ("assets/logo.svg", 2048),
    ("assets/print.png", 131072),
    ("dados/tabela.csv", 32768),
    ("docs/guia.md", 4096),
    ("src/lib.rs", 9216),
    ("src/main.rs", 18432),
    ("tests/teste.rs", 6144),
];

/// Medição do exemplo embutido ("antes").
pub fn exemplo() -> Medicao {
    Medicao::de_arquivos(
        "exemplo-embutido",
        ARQUIVOS_EXEMPLO
            .iter()
            .map(|(caminho, tamanho)| Arquivo::novo(caminho, *tamanho))
            .collect(),
    )
}

/// Segunda medição do exemplo ("depois"), para demonstrar a comparação.
pub fn exemplo_depois() -> Medicao {
    let arquivos = vec![
        Arquivo::novo("Cargo.toml", 512),
        Arquivo::novo("README.md", 10240),
        Arquivo::novo("assets/demo.gif", 294912),
        Arquivo::novo("assets/logo.svg", 2048),
        Arquivo::novo("assets/print.png", 131072),
        Arquivo::novo("assets/video.mp4", 1048576),
        Arquivo::novo("docs/guia.md", 4096),
        Arquivo::novo("src/lib.rs", 9216),
        Arquivo::novo("src/main.rs", 18432),
        Arquivo::novo("tests/teste.rs", 6144),
    ];
    Medicao::de_arquivos("exemplo-embutido (mês seguinte)", arquivos)
}

/// Texto completo da demonstração determinística.
pub fn texto_demo() -> String {
    let antes = exemplo();
    let depois = exemplo_depois();
    let comparacao = crate::snapshot::comparar(&antes, &depois);
    let mut s = String::new();
    s.push_str(&format!("{} — {}\n", crate::NOME, crate::SLOGAN));
    s.push_str("Demonstração com o exemplo embutido (tamanhos fixos, sem rede):\n\n");
    s.push_str(&crate::nucleo::relatorio(&antes));
    s.push_str("\nUm mês depois, comparando os dois snapshots:\n\n");
    s.push_str(&crate::snapshot::relatorio_comparacao(&comparacao));
    s.push_str(
        "\nPara medir uma pasta de verdade:  bin/ara407 scan <pasta>\n\
         Para guardar um snapshot:         bin/ara407 snapshot <pasta> antes.json\n\
         Para comparar dois snapshots:     bin/ara407 compare antes.json depois.json\n\
         Para abrir a interface local:     bin/ara407 serve   (http://127.0.0.1:4070)\n",
    );
    s
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::nucleo::percentual;

    #[test]
    fn ancoras_do_exemplo() {
        let m = exemplo();
        assert_eq!(m.total_bytes, 458240);
        assert_eq!(m.total_arquivos(), 10);
        assert_eq!(m.diretorios, 5);
        let maior = m.maior().unwrap();
        assert_eq!(maior.caminho, "assets/demo.gif");
        assert_eq!(maior.tamanho, 245760);
        assert!((percentual(maior.tamanho, m.total_bytes) - 53.63128491620112).abs() < 1e-9);
    }

    #[test]
    fn agregacoes_do_exemplo() {
        let m = exemplo();
        let ext = m.por_extensao();
        assert_eq!(ext[0].nome, "gif");
        assert_eq!(ext[0].bytes, 245760);
        assert_eq!(ext[1].nome, "png");
        assert_eq!(ext[2].nome, "rs");
        assert_eq!(ext[2].bytes, 33792);
        assert_eq!(ext[2].arquivos, 3);
        let dirs = m.por_diretorio();
        assert_eq!(dirs[0].nome, "assets");
        assert_eq!(dirs[0].bytes, 378880);
        assert_eq!(dirs[1].nome, "dados");
        assert_eq!(dirs[2].nome, "src");
        assert_eq!(dirs[2].bytes, 27648);
    }

    #[test]
    fn pontos_quentes_do_exemplo() {
        let m = exemplo();
        let pontos = m.pontos_quentes();
        // demo.gif 53,63% · print.png 28,60% · .gif 53,63% · assets/ 82,68%.
        assert_eq!(pontos.len(), 4);
        assert_eq!(pontos[0].rotulo, "assets/");
        assert_eq!(pontos[0].bytes, 378880);
    }

    #[test]
    fn comparacao_do_exemplo() {
        let c = crate::snapshot::comparar(&exemplo(), &exemplo_depois());
        assert_eq!(c.total_antes, 458240);
        assert_eq!(c.total_depois, 1525248);
        assert_eq!(c.delta_total, 1067008);
        assert_eq!(c.novos().len(), 1);
        assert_eq!(c.removidos().len(), 1);
        assert_eq!(c.crescidos().len(), 2);
        assert_eq!(c.iguais().len(), 7);
        assert_eq!(c.regressoes().len(), 3);
        assert_eq!(c.mudancas[0].caminho, "assets/video.mp4");
    }

    #[test]
    fn demo_e_deterministica() {
        let a = texto_demo();
        let b = texto_demo();
        assert_eq!(a, b);
        assert!(a.contains("458.240 bytes (447,50 KiB)"));
        assert!(a.contains("1.525.248"));
        assert!(a.contains("Regressões (3):"));
        assert!(a.contains("assets/video.mp4"));
    }
}
