//! Gráfico SVG gerado pelo próprio código (`bin/ara407 grafico`).
//!
//! Barras horizontais por extensão do exemplo embutido, na identidade do
//! espirômetro: papel, azul-petróleo e um toque de laranja de alerta nos
//! pontos quentes. A saída é determinística — o CI regenera e compara
//! byte a byte com o `grafico.svg` versionado.

use crate::nucleo::{humano, inteiro_pt, numero_pt, Medicao};

/// Largura do gráfico.
pub const LARGURA: u32 = 820;
/// Altura do gráfico.
pub const ALTURA: u32 = 460;

const PAPEL: &str = "#f6f1e3";
const PETROLEO: &str = "#0f4c5c";
const PETROLEO_CLARO: &str = "#2a7f8f";
const ALERTA: &str = "#d97b2f";
const TINTA: &str = "#22303a";
const SUAVE: &str = "#7a7263";

fn escapar_xml(texto: &str) -> String {
    texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Gera o SVG das barras por extensão de uma medição.
pub fn grafico_svg(m: &Medicao) -> String {
    let grupos = m.por_extensao();
    let maximo = grupos.iter().map(|g| g.bytes).max().unwrap_or(1).max(1);
    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
        LARGURA, ALTURA, LARGURA, ALTURA
    ));
    s.push_str(&format!(
        "  <rect width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
        LARGURA, ALTURA, PAPEL
    ));
    // Moldura fina, como folha de exame de espirometria.
    s.push_str(&format!(
        "  <rect x=\"14\" y=\"14\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\"/>\n",
        LARGURA - 28,
        ALTURA - 28,
        PETROLEO
    ));
    s.push_str(&format!(
        "  <text x=\"40\" y=\"58\" font-family=\"Georgia, serif\" font-size=\"27\" fill=\"{}\">ARA 407 — Fôlego</text>\n",
        PETROLEO
    ));
    s.push_str(&format!(
        "  <text x=\"40\" y=\"84\" font-family=\"Georgia, serif\" font-size=\"15\" font-style=\"italic\" fill=\"{}\">{} · {} bytes ({}) em {} arquivos</text>\n",
        SUAVE,
        escapar_xml(crate::SLOGAN),
        inteiro_pt(m.total_bytes),
        humano(m.total_bytes),
        m.total_arquivos()
    ));
    // Linha do eixo, como a linha de base do espirômetro.
    s.push_str(&format!(
        "  <line x1=\"40\" y1=\"104\" x2=\"{}\" y2=\"104\" stroke=\"{}\" stroke-width=\"1\"/>\n",
        LARGURA - 40,
        PETROLEO_CLARO
    ));

    let topo = 128.0f64;
    let altura_barra = 26.0f64;
    let passo = 38.0f64;
    let x_rotulo = 40.0f64;
    let x_barra = 170.0f64;
    let largura_max = 430.0f64;
    for (i, g) in grupos.iter().enumerate() {
        let y = topo + i as f64 * passo;
        if y + altura_barra > (ALTURA - 52) as f64 {
            break;
        }
        let largura = (g.bytes as f64 / maximo as f64 * largura_max).max(2.0);
        let cor = if g.percentual >= 50.0 { ALERTA } else { PETROLEO };
        s.push_str(&format!(
            "  <text x=\"{:.0}\" y=\"{:.0}\" font-family=\"ui-monospace, monospace\" font-size=\"14\" fill=\"{}\">.{}</text>\n",
            x_rotulo,
            y + 18.0,
            TINTA,
            escapar_xml(&g.nome)
        ));
        s.push_str(&format!(
            "  <rect x=\"{:.0}\" y=\"{:.0}\" width=\"{:.1}\" height=\"{:.0}\" rx=\"3\" fill=\"{}\"/>\n",
            x_barra, y, largura, altura_barra, cor
        ));
        s.push_str(&format!(
            "  <text x=\"{:.0}\" y=\"{:.0}\" font-family=\"ui-monospace, monospace\" font-size=\"13\" fill=\"{}\">{} bytes · {}%</text>\n",
            x_barra + largura + 10.0,
            y + 18.0,
            TINTA,
            inteiro_pt(g.bytes),
            numero_pt(g.percentual, 2)
        ));
    }

    let nota = m.nota_folego();
    s.push_str(&format!(
        "  <text x=\"40\" y=\"{}\" font-family=\"Georgia, serif\" font-size=\"14\" fill=\"{}\">Nota de fôlego: {}/100 ({}) · maior arquivo: {}</text>\n",
        ALTURA - 30,
        PETROLEO,
        numero_pt(nota, 1),
        m.faixa_folego(),
        escapar_xml(
            &m.maior()
                .map(|a| format!("{} ({} bytes)", a.caminho, inteiro_pt(a.tamanho)))
                .unwrap_or_else(|| "—".to_string())
        )
    ));
    s.push_str("</svg>\n");
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn grafico_do_exemplo() {
        let svg = grafico_svg(&crate::exemplo::exemplo());
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("width=\"820\" height=\"460\""));
        assert!(svg.contains("458.240 bytes (447,50 KiB)"));
        assert!(svg.contains("245.760 bytes · 53,63%"));
        assert!(svg.contains("assets/demo.gif (245.760 bytes)"));
        assert!(svg.ends_with("</svg>\n"));
        // Determinístico.
        assert_eq!(svg, grafico_svg(&crate::exemplo::exemplo()));
    }

    #[test]
    fn grafico_vazio_nao_quebra() {
        let vazia = Medicao::de_arquivos("vazia", vec![]);
        let svg = grafico_svg(&vazia);
        assert!(svg.contains("0 bytes"));
        assert!(svg.contains("100,0/100"));
    }
}
