//! Gráfico SVG gerado pelo próprio código (`bin/ara407 grafico`).
//!
//! Folha de exame do espirômetro de consultório: papel milimétrico
//! (grade fina verde, grade grossa laranja) onde a caneta traça o peso
//! acumulado dos arquivos, do maior para o menor, ao lado de dois
//! mostradores analógicos redondos — nota de fôlego e tamanho total em
//! escala logarítmica — e do carimbo da ficha clínica. A saída é
//! determinística — o CI regenera e compara byte a byte com o
//! `grafico.svg` versionado.

use crate::nucleo::{humano, inteiro_pt, numero_pt, Medicao};

/// Largura do gráfico.
pub const LARGURA: u32 = 820;
/// Altura do gráfico.
pub const ALTURA: u32 = 460;

const CREME: &str = "#fffaf0";
const PAPEL: &str = "#fdf8e7";
const MENTA: &str = "#2e6f5e";
const MENTA_ESCURA: &str = "#1d4a3e";
const MENTA_CLARA: &str = "#dcead9";
const CANETA: &str = "#14506b";
const LARANJA: &str = "#c65d1e";
const VERMELHO: &str = "#a63a2a";
const TINTA: &str = "#26332c";
const SUAVE: &str = "#6d7263";
const GRADE_FINA: &str = "#9fc6a8";
const GRADE_GROSSA: &str = "#dd9a5f";

fn escapar_xml(texto: &str) -> String {
    texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Ponta do ponteiro de um mostrador: fração 0..1 varre 240 graus,
/// de -120 (mínimo) a +120 (máximo), com o zero do ângulo para cima.
fn ponta_ponteiro(cx: f64, cy: f64, raio: f64, fracao: f64) -> (f64, f64) {
    let angulo = (-120.0 + fracao.clamp(0.0, 1.0) * 240.0).to_radians();
    (cx + raio * angulo.sin(), cy - raio * angulo.cos())
}

/// Desenha um mostrador analógico redondo com ticks, ponteiro e leitura.
fn mostrador(
    s: &mut String,
    cx: f64,
    cy: f64,
    fracao: f64,
    rotulos: &[&str],
    cor_ponteiro: &str,
    leitura: &str,
    legenda: &str,
) {
    s.push_str(&format!(
        "  <circle cx=\"{:.0}\" cy=\"{:.0}\" r=\"52\" fill=\"{}\"/>\n",
        cx, cy, MENTA_ESCURA
    ));
    s.push_str(&format!(
        "  <circle cx=\"{:.0}\" cy=\"{:.0}\" r=\"47\" fill=\"{}\" stroke=\"#c9bd9c\"/>\n",
        cx, cy, CREME
    ));
    for (i, rotulo) in rotulos.iter().enumerate() {
        let f = if rotulos.len() > 1 {
            i as f64 / (rotulos.len() - 1) as f64
        } else {
            0.0
        };
        let (x1, y1) = ponta_ponteiro(cx, cy, 38.0, f);
        let (x2, y2) = ponta_ponteiro(cx, cy, 44.0, f);
        let (tx, ty) = ponta_ponteiro(cx, cy, 29.0, f);
        s.push_str(&format!(
            "  <line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"2\"/>\n",
            x1, y1, x2, y2, MENTA_ESCURA
        ));
        s.push_str(&format!(
            "  <text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"'Courier New', monospace\" font-size=\"9.5\" fill=\"{}\">{}</text>\n",
            tx,
            ty + 3.0,
            TINTA,
            escapar_xml(rotulo)
        ));
    }
    let (px, py) = ponta_ponteiro(cx, cy, 36.0, fracao);
    s.push_str(&format!(
        "  <line x1=\"{:.0}\" y1=\"{:.0}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"3.5\" stroke-linecap=\"round\"/>\n",
        cx, cy, px, py, cor_ponteiro
    ));
    s.push_str(&format!(
        "  <circle cx=\"{:.0}\" cy=\"{:.0}\" r=\"6\" fill=\"{}\"/>\n",
        cx, cy, MENTA_ESCURA
    ));
    s.push_str(&format!(
        "  <text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"middle\" font-family=\"'Courier New', monospace\" font-weight=\"bold\" font-size=\"16\" fill=\"{}\">{}</text>\n",
        cx,
        cy + 72.0,
        MENTA_ESCURA,
        escapar_xml(leitura)
    ));
    s.push_str(&format!(
        "  <text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"middle\" font-family=\"Verdana, sans-serif\" font-size=\"9\" letter-spacing=\"2\" fill=\"{}\">{}</text>\n",
        cx,
        cy + 87.0,
        MENTA,
        escapar_xml(legenda)
    ));
}

/// Gera a folha de exame: traçado no papel milimétrico + mostradores.
pub fn grafico_svg(m: &Medicao) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
        LARGURA, ALTURA, LARGURA, ALTURA
    ));
    // Gabinete esmaltado verde-menta com a folha creme por cima.
    s.push_str(&format!(
        "  <rect width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
        LARGURA, ALTURA, MENTA_CLARA
    ));
    s.push_str(&format!(
        "  <rect x=\"12\" y=\"12\" width=\"{}\" height=\"{}\" rx=\"22\" fill=\"#f4edd8\" stroke=\"{}\" stroke-width=\"2.5\"/>\n",
        LARGURA - 24,
        ALTURA - 24,
        MENTA_ESCURA
    ));
    for (cx, cy) in [(30, 30), (790, 30), (30, 430), (790, 430)] {
        s.push_str(&format!(
            "  <circle cx=\"{}\" cy=\"{}\" r=\"6\" fill=\"#9aa39b\" stroke=\"#4c5a50\"/>\n",
            cx, cy
        ));
        s.push_str(&format!(
            "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#46534a\" stroke-width=\"1.6\"/>\n",
            cx - 4,
            cy + 3,
            cx + 4,
            cy - 3
        ));
    }
    // Placa de identificação do aparelho.
    s.push_str(&format!(
        "  <text x=\"44\" y=\"52\" font-family=\"Verdana, sans-serif\" font-size=\"10\" letter-spacing=\"3\" fill=\"{}\">CLÍNICA DE DESEMPENHO LOCAL · MODELO 407</text>\n",
        MENTA
    ));
    s.push_str(&format!(
        "  <text x=\"44\" y=\"84\" font-family=\"Georgia, serif\" font-size=\"29\" fill=\"{}\">ARA 407 — Fôlego</text>\n",
        MENTA_ESCURA
    ));
    s.push_str(&format!(
        "  <text x=\"44\" y=\"106\" font-family=\"Georgia, serif\" font-size=\"14.5\" font-style=\"italic\" fill=\"{}\">{} · {} bytes ({}) em {} arquivos</text>\n",
        SUAVE,
        escapar_xml(crate::SLOGAN),
        inteiro_pt(m.total_bytes),
        humano(m.total_bytes),
        m.total_arquivos()
    ));

    // Papel milimétrico do tambor: x 84..548, y 132..372.
    let (x0, x1, y0, y1) = (84.0f64, 548.0f64, 132.0f64, 372.0f64);
    s.push_str(&format!(
        "  <rect x=\"{:.0}\" y=\"{:.0}\" width=\"{:.0}\" height=\"{:.0}\" fill=\"{}\" stroke=\"#d8cba4\"/>\n",
        x0,
        y0,
        x1 - x0,
        y1 - y0,
        PAPEL
    ));
    let mut gx = x0;
    while gx <= x1 + 0.1 {
        let grossa = ((gx - x0) / 58.0).fract().abs() < 0.01;
        s.push_str(&format!(
            "  <line x1=\"{:.1}\" y1=\"{:.0}\" x2=\"{:.1}\" y2=\"{:.0}\" stroke=\"{}\" stroke-width=\"{}\"/>\n",
            gx,
            y0,
            gx,
            y1,
            if grossa { GRADE_GROSSA } else { GRADE_FINA },
            if grossa { "1.1" } else { "0.6" }
        ));
        gx += 11.6;
    }
    let mut gy = y0;
    while gy <= y1 + 0.1 {
        let grossa = ((gy - y0) / 60.0).fract().abs() < 0.01;
        s.push_str(&format!(
            "  <line x1=\"{:.0}\" y1=\"{:.1}\" x2=\"{:.0}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"{}\"/>\n",
            x0,
            gy,
            x1,
            gy,
            if grossa { GRADE_GROSSA } else { GRADE_FINA },
            if grossa { "1.1" } else { "0.6" }
        ));
        gy += 12.0;
    }
    for (rotulo, fracao) in [("100%", 1.0), ("75%", 0.75), ("50%", 0.5), ("25%", 0.25), ("0", 0.0)] {
        s.push_str(&format!(
            "  <text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"end\" font-family=\"'Courier New', monospace\" font-size=\"11\" fill=\"{}\">{}</text>\n",
            x0 - 7.0,
            y1 - fracao * (y1 - y0) + 4.0,
            SUAVE,
            rotulo
        ));
    }
    s.push_str(&format!(
        "  <text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"end\" font-family=\"'Courier New', monospace\" font-size=\"11\" fill=\"{}\">arquivos, do maior para o menor →</text>\n",
        x1,
        y1 + 18.0,
        SUAVE
    ));

    // O traçado da caneta: peso acumulado, do maior arquivo ao menor.
    let mut tamanhos: Vec<u64> = m.arquivos.iter().map(|a| a.tamanho).collect();
    tamanhos.sort_unstable_by(|a, b| b.cmp(a));
    let mut pontos: Vec<(f64, f64)> = vec![(x0, y1)];
    let mut acumulado: u64 = 0;
    for (i, tamanho) in tamanhos.iter().enumerate() {
        acumulado += tamanho;
        let x = x0 + (i + 1) as f64 / tamanhos.len().max(1) as f64 * (x1 - x0);
        let y = if m.total_bytes > 0 {
            y1 - acumulado as f64 / m.total_bytes as f64 * (y1 - y0)
        } else {
            y1
        };
        pontos.push((x, y));
    }
    let mut caminho = format!("M{:.1} {:.1}", pontos[0].0, pontos[0].1);
    for par in pontos.windows(2) {
        caminho.push_str(&format!(" L{:.1} {:.1}", par[1].0, par[1].1));
    }
    s.push_str(&format!(
        "  <path d=\"{} L{:.0} {:.0} L{:.0} {:.0} Z\" fill=\"{}\" opacity=\"0.35\"/>\n",
        caminho, x1, y1, x0, y1, MENTA_CLARA
    ));
    s.push_str(&format!(
        "  <path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"3\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>\n",
        caminho, CANETA
    ));
    for (x, y) in &pontos[1..] {
        s.push_str(&format!(
            "  <circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3.2\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.8\"/>\n",
            x, y, PAPEL, CANETA
        ));
    }
    // Bico da caneta pousado no fim do traçado.
    let (fim_x, fim_y) = *pontos.last().unwrap();
    s.push_str(&format!(
        "  <path d=\"M{:.1} {:.1} L{:.1} {:.1} L{:.1} {:.1} L{:.1} {:.1} Z\" fill=\"#4a3428\"/>\n",
        fim_x,
        fim_y,
        fim_x + 13.0,
        fim_y - 19.0,
        fim_x + 19.0,
        fim_y - 13.0,
        fim_x + 6.0,
        fim_y + 4.0
    ));

    // Anotação datilografada do primeiro sopro + extensão mais pesada.
    if let Some(maior) = m.maior() {
        let percentual = if m.total_bytes > 0 {
            maior.tamanho as f64 * 100.0 / m.total_bytes as f64
        } else {
            0.0
        };
        s.push_str(&format!(
            "  <text x=\"{:.0}\" y=\"{:.0}\" font-family=\"'Courier New', monospace\" font-size=\"13\" fill=\"{}\">1º sopro: {} = {}% do peso</text>\n",
            x0 + 14.0,
            y0 + 24.0,
            CANETA,
            escapar_xml(&maior.caminho),
            numero_pt(percentual, 2)
        ));
    }
    if let Some(grupo) = m.por_extensao().first() {
        s.push_str(&format!(
            "  <text x=\"{:.0}\" y=\"{:.0}\" font-family=\"'Courier New', monospace\" font-size=\"13\" fill=\"{}\">extensão mais pesada: .{} — {} bytes · {}%</text>\n",
            x0 + 14.0,
            y0 + 44.0,
            TINTA,
            escapar_xml(&grupo.nome),
            inteiro_pt(grupo.bytes),
            numero_pt(grupo.percentual, 2)
        ));
    }

    // Mostradores analógicos: nota e tamanho (escala log 1 KB..1 GB).
    let nota = m.nota_folego();
    mostrador(
        &mut s,
        648.0,
        186.0,
        nota / 100.0,
        &["0", "20", "40", "60", "80", "100"],
        LARANJA,
        &format!("{}/100", numero_pt(nota, 1)),
        "NOTA DE FÔLEGO",
    );
    let fracao_tamanho = if m.total_bytes > 0 {
        ((m.total_bytes as f64).log10() - 3.0) / 6.0
    } else {
        0.0
    };
    mostrador(
        &mut s,
        648.0,
        330.0,
        fracao_tamanho,
        &["1K", "10K", "100K", "1M", "10M", "100M", "1G"],
        CANETA,
        &format!("{} B", inteiro_pt(m.total_bytes)),
        "TAMANHO · LOG",
    );

    // Rodapé da ficha + carimbo.
    s.push_str(&format!(
        "  <text x=\"44\" y=\"424\" font-family=\"'Courier New', monospace\" font-size=\"13.5\" fill=\"{}\">Diagnóstico: {} · maior arquivo: {}</text>\n",
        MENTA_ESCURA,
        m.faixa_folego(),
        escapar_xml(
            &m.maior()
                .map(|a| format!("{} ({} bytes)", a.caminho, inteiro_pt(a.tamanho)))
                .unwrap_or_else(|| "—".to_string())
        )
    ));
    s.push_str(&format!(
        "  <g transform=\"rotate(-7 716 78)\" opacity=\"0.85\">\n    <rect x=\"648\" y=\"56\" width=\"136\" height=\"42\" rx=\"4\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.5\"/>\n    <text x=\"716\" y=\"74\" text-anchor=\"middle\" font-family=\"'Courier New', monospace\" font-weight=\"bold\" font-size=\"13\" letter-spacing=\"2\" fill=\"{}\">EXAME LOCAL</text>\n    <text x=\"716\" y=\"92\" text-anchor=\"middle\" font-family=\"'Courier New', monospace\" font-weight=\"bold\" font-size=\"13\" letter-spacing=\"2\" fill=\"{}\">SEM REDE</text>\n  </g>\n",
        VERMELHO, VERMELHO, VERMELHO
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
        assert!(svg.contains("EXAME LOCAL"));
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
