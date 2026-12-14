//! Interface web local e API JSON, com servidor HTTP mínimo em `std::net`.
//!
//! O servidor escuta somente em `127.0.0.1:4070`: nada sai da máquina.
//! A decisão de rotas fica em [`tratar`], uma função pura (método, caminho,
//! corpo) → (status, tipo, corpo), testável sem abrir socket.
//!
//! Rotas:
//! - `GET /` — página do espirômetro;
//! - `GET /api/saude` — `{"ok":true,...}`;
//! - `GET /api/exemplo` — medição do exemplo embutido;
//! - `GET /api/scan?pasta=<caminho>` — mede uma pasta local;
//! - `GET /api/comparar-exemplo` — comparação do exemplo (antes/depois);
//! - `POST /api/compare` — corpo `{"antes":<snapshot>,"depois":<snapshot>}`.
//!
//! Status: 200 sucesso, 400 entrada inválida, 404 rota desconhecida,
//! 405 método não permitido na rota.

use crate::exemplo::{exemplo, exemplo_depois};
use crate::json::{analisar, Valor};
use crate::nucleo::medir_pasta;
use crate::snapshot::{comparacao_para_json, comparar, medicao_de_json, medicao_para_json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;

/// Resposta HTTP já decidida, pronta para ser escrita no socket.
#[derive(Debug, Clone, PartialEq)]
pub struct Resposta {
    pub status: u16,
    pub tipo: &'static str,
    pub corpo: String,
}

fn json_resposta(status: u16, valor: Valor) -> Resposta {
    Resposta {
        status,
        tipo: "application/json; charset=utf-8",
        corpo: valor.para_texto(),
    }
}

fn erro(status: u16, mensagem: &str) -> Resposta {
    json_resposta(
        status,
        Valor::objeto(vec![
            ("erro", Valor::texto(mensagem)),
            ("ok", Valor::Bool(false)),
        ]),
    )
}

/// Decodifica `%XX` e `+` de um componente de query string.
pub fn decodificar_url(texto: &str) -> String {
    let bytes = texto.as_bytes();
    let mut saida: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                saida.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        saida.push(b);
                        i += 3;
                    }
                    Err(_) => {
                        saida.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b => {
                saida.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&saida).to_string()
}

/// Extrai um parâmetro da query string (`a=1&b=2`).
pub fn parametro(query: &str, nome: &str) -> Option<String> {
    for par in query.split('&') {
        if let Some((chave, valor)) = par.split_once('=') {
            if decodificar_url(chave) == nome {
                return Some(decodificar_url(valor));
            }
        }
    }
    None
}

/// Decide a resposta para uma requisição. Função pura, sem socket.
pub fn tratar(metodo: &str, caminho_bruto: &str, corpo: &str) -> Resposta {
    let (caminho, query) = match caminho_bruto.split_once('?') {
        Some((c, q)) => (c, q),
        None => (caminho_bruto, ""),
    };
    let rotas_get = [
        "/",
        "/api/saude",
        "/api/exemplo",
        "/api/scan",
        "/api/comparar-exemplo",
    ];
    match (metodo, caminho) {
        ("GET", "/") => Resposta {
            status: 200,
            tipo: "text/html; charset=utf-8",
            corpo: pagina().to_string(),
        },
        ("GET", "/api/saude") => json_resposta(
            200,
            Valor::objeto(vec![
                ("ferramenta", Valor::texto("ara407-folego")),
                ("ok", Valor::Bool(true)),
                ("porta", Valor::inteiro(crate::PORTA as u64)),
                ("slogan", Valor::texto(crate::SLOGAN)),
            ]),
        ),
        ("GET", "/api/exemplo") => json_resposta(200, medicao_para_json(&exemplo())),
        ("GET", "/api/comparar-exemplo") => {
            json_resposta(200, comparacao_para_json(&comparar(&exemplo(), &exemplo_depois())))
        }
        ("GET", "/api/scan") => {
            let pasta = match parametro(query, "pasta") {
                Some(p) if !p.trim().is_empty() => p,
                _ => return erro(400, "parâmetro \"pasta\" é obrigatório"),
            };
            match medir_pasta(Path::new(&pasta)) {
                Ok(medicao) => json_resposta(200, medicao_para_json(&medicao)),
                Err(mensagem) => erro(400, &mensagem),
            }
        }
        ("POST", "/api/compare") => {
            let valor = match analisar(corpo) {
                Ok(v) => v,
                Err(e) => return erro(400, &e),
            };
            let antes = valor.get("antes").or_else(|| valor.get("a"));
            let depois = valor.get("depois").or_else(|| valor.get("b"));
            let (antes, depois) = match (antes, depois) {
                (Some(a), Some(d)) => (a, d),
                _ => {
                    return erro(
                        400,
                        "corpo precisa de \"antes\" e \"depois\" (snapshots)",
                    )
                }
            };
            match (medicao_de_json(antes), medicao_de_json(depois)) {
                (Ok(a), Ok(d)) => json_resposta(200, comparacao_para_json(&comparar(&a, &d))),
                (Err(e), _) | (_, Err(e)) => erro(400, &e),
            }
        }
        _ if rotas_get.contains(&caminho) || caminho == "/api/compare" => {
            erro(405, "método não permitido nesta rota")
        }
        _ => erro(404, "rota não encontrada"),
    }
}

/// Sobe o servidor em `127.0.0.1:4070` e atende até ser interrompido.
pub fn servir() -> Result<(), String> {
    let endereco = format!("{}:{}", crate::ENDERECO, crate::PORTA);
    let ouvinte = TcpListener::bind(&endereco)
        .map_err(|e| format!("não consegui escutar em {}: {}", endereco, e))?;
    println!("{} — {}", crate::NOME, crate::SLOGAN);
    println!("Interface local em http://{} (Ctrl+C para parar)", endereco);
    for fluxo in ouvinte.incoming() {
        match fluxo {
            Ok(mut conexao) => {
                let _ = atender(&mut conexao);
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

fn atender(conexao: &mut TcpStream) -> std::io::Result<()> {
    let mut buffer = Vec::new();
    let mut pedaco = [0u8; 4096];
    // Lê até o fim dos cabeçalhos; depois completa o corpo pelo
    // Content-Length, com teto de 8 MiB para não engolir a memória.
    let fim_cabecalhos;
    loop {
        let lidos = conexao.read(&mut pedaco)?;
        if lidos == 0 {
            return Ok(());
        }
        buffer.extend_from_slice(&pedaco[..lidos]);
        if let Some(pos) = encontrar(&buffer, b"\r\n\r\n") {
            fim_cabecalhos = pos + 4;
            break;
        }
        if buffer.len() > 64 * 1024 {
            return responder(conexao, &erro(400, "cabeçalhos grandes demais"));
        }
    }
    let cabecalhos = String::from_utf8_lossy(&buffer[..fim_cabecalhos]).to_string();
    let mut linhas = cabecalhos.lines();
    let primeira = linhas.next().unwrap_or("");
    let mut partes = primeira.split_whitespace();
    let metodo = partes.next().unwrap_or("GET").to_string();
    let caminho = partes.next().unwrap_or("/").to_string();
    let mut tamanho_corpo = 0usize;
    for linha in linhas {
        if let Some((nome, valor)) = linha.split_once(':') {
            if nome.trim().eq_ignore_ascii_case("content-length") {
                tamanho_corpo = valor.trim().parse().unwrap_or(0);
            }
        }
    }
    if tamanho_corpo > 8 * 1024 * 1024 {
        return responder(conexao, &erro(400, "corpo grande demais (máx. 8 MiB)"));
    }
    let mut corpo_bytes = buffer[fim_cabecalhos..].to_vec();
    while corpo_bytes.len() < tamanho_corpo {
        let lidos = conexao.read(&mut pedaco)?;
        if lidos == 0 {
            break;
        }
        corpo_bytes.extend_from_slice(&pedaco[..lidos]);
    }
    corpo_bytes.truncate(tamanho_corpo);
    let corpo = String::from_utf8_lossy(&corpo_bytes).to_string();
    let resposta = tratar(&metodo, &caminho, &corpo);
    responder(conexao, &resposta)
}

fn encontrar(haystack: &[u8], agulha: &[u8]) -> Option<usize> {
    haystack
        .windows(agulha.len())
        .position(|janela| janela == agulha)
}

fn responder(conexao: &mut TcpStream, resposta: &Resposta) -> std::io::Result<()> {
    let razao = match resposta.status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let cabecalho = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        resposta.status,
        razao,
        resposta.tipo,
        resposta.corpo.len()
    );
    conexao.write_all(cabecalho.as_bytes())?;
    conexao.write_all(resposta.corpo.as_bytes())?;
    conexao.flush()
}

/// A página do espirômetro de consultório anos 50: gabinete esmaltado
/// verde-menta, tambor de papel milimétrico onde a caneta traça o peso
/// acumulado dos arquivos, dois mostradores analógicos redondos (nota e
/// tamanho em escala log) e a ficha clínica datilografada e carimbada.
/// Sem fontes externas, sem rede: tudo embutido neste texto.
pub fn pagina() -> &'static str {
    PAGINA
}

const PAGINA: &str = r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ARA 407 — Fôlego · espirômetro local</title>
<style>
  :root{
    --parede:#a9c4ae; --azulejo:#b7d0ba; --esmalte:#f4edd8; --creme:#fffaf0;
    --menta:#2e6f5e; --menta-escura:#1d4a3e; --menta-clara:#dcead9;
    --tinta:#26332c; --tinta-azul:#174e63; --caneta:#14506b;
    --laranja:#c65d1e; --vermelho:#a63a2a; --linha:#c9bd9c; --suave:#6d7263;
  }
  *{box-sizing:border-box}
  body{margin:0;color:var(--tinta);padding:26px 14px 44px;
    font-family:Verdana,Geneva,Tahoma,sans-serif;
    background:
      repeating-linear-gradient(0deg,transparent 0 46px,rgba(29,74,62,.16) 46px 48px),
      repeating-linear-gradient(90deg,transparent 0 46px,rgba(29,74,62,.16) 46px 48px),
      linear-gradient(180deg,var(--azulejo),var(--parede));}
  :focus-visible{outline:3px solid var(--laranja);outline-offset:2px}

  /* ---------- o aparelho: gabinete esmaltado de consultório ---------- */
  .aparelho{position:relative;max-width:1040px;margin:0 auto;background:var(--esmalte);
    border:3px solid var(--menta-escura);border-radius:30px;
    padding:26px 30px 24px;
    box-shadow:0 14px 28px rgba(29,74,62,.35),inset 0 2px 0 #fffdf4,
               inset 0 -10px 18px rgba(46,111,94,.14)}
  .parafuso{position:absolute;width:17px;height:17px;border-radius:50%;
    background:radial-gradient(circle at 35% 30%,#f2f2ea,#9aa39b 55%,#5d6a61);
    border:1px solid #4c5a50}
  .parafuso::after{content:"";position:absolute;left:2px;right:2px;top:7px;height:2px;
    background:#46534a;transform:rotate(38deg)}
  .p1{top:12px;left:12px}.p2{top:12px;right:12px}
  .p3{bottom:12px;left:12px}.p4{bottom:12px;right:12px}

  .placa{display:flex;align-items:center;gap:18px;flex-wrap:wrap;
    border:2px solid var(--menta);border-radius:14px;background:var(--creme);
    padding:12px 20px 14px;box-shadow:inset 0 0 0 4px var(--menta-clara)}
  .placa .emblema{flex:0 0 auto}
  .placa .titulos{flex:1 1 300px}
  .fabrica{margin:0;font-size:10.5px;letter-spacing:.24em;color:var(--menta);
    text-transform:uppercase}
  h1{margin:2px 0 0;font-family:Georgia,'Palatino Linotype',serif;font-weight:normal;
     font-size:37px;line-height:1.05;color:var(--menta-escura)}
  .slogan{margin:3px 0 0;font-family:Georgia,serif;font-style:italic;
    font-size:16.5px;color:var(--suave)}
  .serie{font-family:'Courier New',Courier,monospace;font-size:12.5px;text-align:right;
    color:var(--menta-escura);border-left:1px dashed var(--linha);padding-left:16px}
  .serie b{font-size:19px}

  /* ---------- admissão: linha de formulário datilografado ---------- */
  .admissao{margin-top:18px;background:var(--creme);border:1.5px solid var(--linha);
    border-radius:6px;padding:14px 18px 12px;
    background-image:repeating-linear-gradient(0deg,transparent 0 27px,rgba(46,111,94,.07) 27px 28px)}
  .admissao label{display:block;font-size:10.5px;letter-spacing:.22em;
    text-transform:uppercase;color:var(--menta)}
  .admissao .linha-form{display:flex;gap:10px;flex-wrap:wrap;align-items:flex-end;margin-top:4px}
  .admissao input{flex:1 1 300px;background:transparent;border:0;
    border-bottom:2px dotted var(--menta);border-radius:0;padding:7px 4px 5px;
    font-family:'Courier New',Courier,monospace;font-size:16px;color:var(--tinta-azul)}
  .admissao input::placeholder{color:#9aa08d}
  button{font-family:Verdana,Geneva,sans-serif;font-size:13px;letter-spacing:.04em;
    padding:11px 18px;border-radius:999px;cursor:pointer;color:#fdf6e3;
    background:var(--menta-escura);border:2px solid #12332a;
    box-shadow:0 3px 0 #12332a}
  button:active{transform:translateY(2px);box-shadow:0 1px 0 #12332a}
  button.baquelite{background:#4a3428;border-color:#2e2018;box-shadow:0 3px 0 #2e2018}
  button.claro{background:var(--menta-clara);color:var(--menta-escura);
    border-color:var(--menta);box-shadow:0 3px 0 var(--menta)}
  #erro{display:none;margin:10px 0 0;color:var(--vermelho);
    font-family:'Courier New',Courier,monospace;font-size:14px}
  #origem{margin:9px 0 0;font-family:'Courier New',Courier,monospace;
    font-size:13.5px;color:var(--suave)}

  /* ---------- painel: tambor de papel + mostradores ---------- */
  .painel{display:grid;grid-template-columns:minmax(0,1fr) 248px;gap:20px;margin-top:20px}
  @media(max-width:820px){.painel{grid-template-columns:1fr}}
  .tambor{background:#e9e2c9;border:2px solid var(--menta-escura);border-radius:16px;
    padding:0 0 12px;overflow:hidden;box-shadow:inset 0 3px 10px rgba(29,74,62,.25)}
  .tambor .faixa{display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap;
    background:var(--menta);color:#eef5e6;padding:8px 16px;
    font-size:10.5px;letter-spacing:.2em;text-transform:uppercase}
  .tambor .faixa .legenda-canetas{letter-spacing:.05em;text-transform:none;font-size:11.5px}
  .papel{position:relative;margin:14px 14px 0;background:#fdf8e7;
    border:1px solid #d8cba4;box-shadow:0 2px 5px rgba(60,50,20,.25)}
  .papel::before{content:"";position:absolute;top:0;bottom:0;left:0;width:20px;
    background-image:radial-gradient(circle at 10px 14px,#e9e2c9 4.5px,transparent 5px);
    background-size:20px 34px;background-repeat:repeat-y;
    border-right:1px dashed #d8cba4}
  .papel svg{display:block;width:100%;height:auto}
  .tambor .leitura{margin:11px 18px 0;font-family:'Courier New',Courier,monospace;
    font-size:13.5px;line-height:1.5;color:var(--tinta)}

  .mostradores{display:flex;flex-direction:column;gap:20px}
  @media(max-width:820px){.mostradores{flex-direction:row;flex-wrap:wrap}
    .mostrador{flex:1 1 220px}}
  .mostrador{background:var(--creme);border:2px solid var(--menta-escura);
    border-radius:18px;padding:14px 12px 12px;text-align:center;
    box-shadow:inset 0 0 0 4px var(--menta-clara),0 3px 8px rgba(29,74,62,.2)}
  .mostrador svg{display:block;margin:0 auto;width:186px;max-width:100%;height:auto}
  .mostrador .valor{font-family:'Courier New',Courier,monospace;font-weight:bold;
    font-size:27px;color:var(--menta-escura);line-height:1.15;margin-top:2px}
  .mostrador .rotulo{font-size:10px;letter-spacing:.2em;text-transform:uppercase;
    color:var(--menta)}
  .mostrador .detalhe{font-family:Georgia,serif;font-style:italic;
    font-size:14px;color:var(--suave)}
  .ponteiro{transition:transform 1.1s cubic-bezier(.25,1.4,.45,1)}

  /* ---------- ficha clínica carimbada ---------- */
  .ficha{position:relative;margin-top:22px;background:var(--creme);
    border:1.5px solid var(--linha);border-radius:6px;padding:20px 24px 22px;
    box-shadow:0 3px 8px rgba(60,50,20,.18);
    background-image:repeating-linear-gradient(0deg,transparent 0 27px,rgba(46,111,94,.06) 27px 28px)}
  .ficha::before{content:"";position:absolute;top:0;bottom:0;left:44px;width:1px;
    background:rgba(198,93,30,.4)}
  .ficha-topo{display:flex;justify-content:space-between;align-items:flex-start;gap:16px}
  h2{margin:0 0 4px 34px;font-family:Georgia,serif;font-weight:normal;
     font-size:24px;color:var(--menta-escura)}
  h3{margin:22px 0 10px;font-size:11px;letter-spacing:.22em;text-transform:uppercase;
     color:var(--menta);font-weight:bold}
  .carimbo{flex:0 0 auto;transform:rotate(-6deg);text-align:center;
    border:2.5px solid var(--vermelho);border-radius:4px;color:var(--vermelho);
    font-family:'Courier New',Courier,monospace;font-weight:bold;font-size:13px;
    letter-spacing:.14em;padding:6px 12px;opacity:.82;line-height:1.35}
  .campos{margin:10px 0 0 34px;display:grid;grid-template-columns:1fr 1fr;gap:4px 34px}
  @media(max-width:700px){.campos{grid-template-columns:1fr}}
  .campo{display:flex;align-items:baseline;gap:8px;padding:5px 0}
  .campo dt{font-size:10.5px;letter-spacing:.16em;text-transform:uppercase;
    color:var(--suave);white-space:nowrap}
  .campo dd{margin:0;flex:1;font-family:'Courier New',Courier,monospace;font-size:15px;
    color:var(--tinta-azul);border-bottom:1.5px dotted var(--linha);padding-bottom:2px;
    overflow-wrap:anywhere}
  .ficha-grade{display:grid;grid-template-columns:1fr 1.25fr;gap:8px 40px;margin-left:34px}
  @media(max-width:820px){.ficha-grade{grid-template-columns:1fr}}
  .linha-tinta{display:grid;grid-template-columns:64px 1fr auto;gap:10px;align-items:center;
    font-family:'Courier New',Courier,monospace;font-size:13.5px;padding:4.5px 0;
    border-bottom:1px dotted var(--linha)}
  .linha-tinta .trilho{height:9px;background:rgba(46,111,94,.14)}
  .linha-tinta .tinta{height:9px;background:var(--caneta)}
  .linha-tinta .tinta.alerta{background:var(--laranja)}
  table{width:100%;border-collapse:collapse;
    font-family:'Courier New',Courier,monospace;font-size:13.5px}
  th{text-align:left;font-weight:normal;font-size:10.5px;letter-spacing:.16em;
     text-transform:uppercase;color:var(--suave);padding:4px 6px;
     border-bottom:1.5px solid var(--linha)}
  td{padding:5px 6px;border-bottom:1px dotted var(--linha);overflow-wrap:anywhere}
  td.num,th.num{text-align:right;white-space:nowrap}
  .regressao{color:var(--vermelho);font-weight:bold}
  .retorno{margin:6px 0 0 34px}
  .retorno .resumo-retorno{font-family:'Courier New',Courier,monospace;font-size:14px}
  footer{margin-top:20px;text-align:center;font-family:Georgia,serif;font-style:italic;
    font-size:13.5px;color:var(--menta-escura)}
  @media(prefers-reduced-motion:reduce){
    .ponteiro{transition:none}button:active{transform:none}}
</style>
</head>
<body>
<main class="aparelho" aria-label="Espirômetro local do ARA 407">
  <span class="parafuso p1" aria-hidden="true"></span>
  <span class="parafuso p2" aria-hidden="true"></span>
  <span class="parafuso p3" aria-hidden="true"></span>
  <span class="parafuso p4" aria-hidden="true"></span>

  <div class="placa">
    <svg class="emblema" width="64" height="64" viewBox="0 0 64 64" aria-hidden="true">
      <circle cx="32" cy="32" r="29" fill="#dcead9" stroke="#1d4a3e" stroke-width="2.5"/>
      <path d="M14 42 A20 20 0 0 1 50 42" fill="none" stroke="#2e6f5e" stroke-width="4"/>
      <line x1="32" y1="42" x2="44" y2="24" stroke="#c65d1e" stroke-width="3.5" stroke-linecap="round"/>
      <circle cx="32" cy="42" r="4" fill="#1d4a3e"/>
      <path d="M18 50 q14 6 28 0" fill="none" stroke="#2e6f5e" stroke-width="2"/>
    </svg>
    <div class="titulos">
      <p class="fabrica">Clínica de desempenho local · modelo 407</p>
      <h1>ARA 407 — Fôlego</h1>
      <p class="slogan">Quanto ar o seu projeto respira</p>
    </div>
    <div class="serie">ESPIRÔMETRO Nº <b>407</b><br>127.0.0.1:4070<br>sem rede, sem nuvem</div>
  </div>

  <section class="admissao" aria-label="Admissão do exame">
    <label for="pasta">Paciente — pasta a examinar nesta máquina</label>
    <div class="linha-form">
      <input id="pasta" type="text" autocomplete="off" spellcheck="false"
             placeholder="/home/voce/projeto">
      <button id="medir" type="button">Soprar · medir pasta</button>
      <button id="exemplo" type="button" class="claro">Exame de exemplo</button>
      <button id="comparar" type="button" class="baquelite">Retorno · comparar</button>
    </div>
    <p id="erro" role="alert"></p>
    <p id="origem">Admissão: mostrando o exemplo embutido, de tamanhos fixos.</p>
  </section>

  <div class="painel">
    <section class="tambor" aria-labelledby="titulo-tracado">
      <div class="faixa">
        <span id="titulo-tracado">Papel milimétrico · traçado do exame</span>
        <span class="legenda-canetas">caneta azul: peso acumulado · laranja: retorno</span>
      </div>
      <div class="papel">
        <svg id="tracado" viewBox="0 0 640 360" role="img"
             aria-label="Traçado em papel milimétrico do peso acumulado dos arquivos, do maior para o menor">
          <defs>
            <pattern id="grade-fina" width="13.7" height="13.6" patternUnits="userSpaceOnUse" x="56" y="44">
              <path d="M13.7 0H0V13.6" fill="none" stroke="#9fc6a8" stroke-width="0.7"/>
            </pattern>
            <pattern id="grade-grossa" width="68.5" height="68" patternUnits="userSpaceOnUse" x="56" y="44">
              <path d="M68.5 0H0V68" fill="none" stroke="#dd9a5f" stroke-width="1.1"/>
            </pattern>
          </defs>
          <rect x="56" y="44" width="548" height="272" fill="url(#grade-fina)"/>
          <rect x="56" y="44" width="548" height="272" fill="url(#grade-grossa)"/>
          <g font-family="'Courier New',monospace" font-size="12" fill="#6d7263">
            <text x="48" y="48" text-anchor="end">100%</text>
            <text x="48" y="116" text-anchor="end">75%</text>
            <text x="48" y="184" text-anchor="end">50%</text>
            <text x="48" y="252" text-anchor="end">25%</text>
            <text x="48" y="320" text-anchor="end">0</text>
            <text x="604" y="338" text-anchor="end">arquivos, do maior para o menor →</text>
            <text x="60" y="338">peso acumulado do projeto</text>
          </g>
          <path id="area" fill="rgba(46,111,94,.16)" stroke="none" d=""/>
          <path id="curva-retorno" fill="none" stroke="#c65d1e" stroke-width="2.6"
                stroke-dasharray="7 5" stroke-linejoin="round" d="" style="display:none"/>
          <path id="curva" fill="none" stroke="#14506b" stroke-width="3.2"
                stroke-linejoin="round" stroke-linecap="round" d=""/>
          <g id="pontos"></g>
          <g id="caneta" aria-hidden="true">
            <path d="M0 0 L13 -19 L19 -13 L6 4 Z" fill="#4a3428"/>
            <path d="M0 0 L6 4 L3 7 Z" fill="#c65d1e"/>
          </g>
          <text id="anotacao" x="70" y="66" font-family="'Courier New',monospace"
                font-size="13.5" fill="#14506b"></text>
        </svg>
      </div>
      <p class="leitura" id="leitura-curva">A caneta desenha quanto do peso total
      cada arquivo acrescenta, do maior para o menor: subida íngreme no começo
      significa projeto concentrado em poucos arquivos.</p>
    </section>

    <div class="mostradores">
      <section class="mostrador" aria-label="Mostrador da nota de fôlego">
        <svg viewBox="0 0 200 200" role="img" aria-label="Mostrador analógico da nota de fôlego, de 0 a 100">
          <circle cx="100" cy="100" r="94" fill="#1d4a3e"/>
          <circle cx="100" cy="100" r="86" fill="#fffaf0" stroke="#c9bd9c" stroke-width="1.5"/>
          <path d="M38.6 137.2 A71 71 0 0 1 161.4 137.2" fill="none" stroke="#dcead9" stroke-width="9"/>
          <g id="ticks-nota"></g>
          <line id="ponteiro-nota" class="ponteiro" x1="100" y1="112" x2="100" y2="38"
                stroke="#c65d1e" stroke-width="4" stroke-linecap="round"
                style="transform-origin:100px 100px;transform:rotate(-120deg)"/>
          <circle cx="100" cy="100" r="9" fill="#1d4a3e"/>
          <circle cx="100" cy="100" r="3.5" fill="#c9bd9c"/>
          <text x="100" y="152" text-anchor="middle" font-family="Georgia,serif"
                font-size="13" font-style="italic" fill="#6d7263">nota</text>
        </svg>
        <div class="valor" id="nota">–</div>
        <div class="rotulo">Nota de fôlego · 0–100</div>
        <div class="detalhe" id="faixa">aguardando o sopro…</div>
      </section>

      <section class="mostrador" aria-label="Mostrador do tamanho total">
        <svg viewBox="0 0 200 200" role="img" aria-label="Mostrador analógico do tamanho total, em escala logarítmica de 1 KB a 1 GB">
          <circle cx="100" cy="100" r="94" fill="#1d4a3e"/>
          <circle cx="100" cy="100" r="86" fill="#fffaf0" stroke="#c9bd9c" stroke-width="1.5"/>
          <path d="M38.6 137.2 A71 71 0 0 1 161.4 137.2" fill="none" stroke="#f3ddc8" stroke-width="9"/>
          <g id="ticks-tamanho"></g>
          <line id="ponteiro-tamanho" class="ponteiro" x1="100" y1="112" x2="100" y2="38"
                stroke="#14506b" stroke-width="4" stroke-linecap="round"
                style="transform-origin:100px 100px;transform:rotate(-120deg)"/>
          <circle cx="100" cy="100" r="9" fill="#1d4a3e"/>
          <circle cx="100" cy="100" r="3.5" fill="#c9bd9c"/>
          <text x="100" y="152" text-anchor="middle" font-family="Georgia,serif"
                font-size="13" font-style="italic" fill="#6d7263">tamanho</text>
        </svg>
        <div class="valor" id="total">–</div>
        <div class="rotulo">Tamanho total · escala log</div>
        <div class="detalhe" id="total-detalhe">1 KB a 1 GB no mostrador</div>
      </section>
    </div>
  </div>

  <section class="ficha" aria-labelledby="titulo-ficha">
    <div class="ficha-topo">
      <h2 id="titulo-ficha">Ficha clínica do exame</h2>
      <div class="carimbo" aria-hidden="true">EXAME LOCAL<br>SEM REDE</div>
    </div>
    <dl class="campos">
      <div class="campo"><dt>Paciente</dt><dd id="f-raiz">–</dd></div>
      <div class="campo"><dt>Diagnóstico</dt><dd id="f-diagnostico">–</dd></div>
      <div class="campo"><dt>Arquivos</dt><dd id="f-arquivos">–</dd></div>
      <div class="campo"><dt>Diretórios</dt><dd id="f-diretorios">–</dd></div>
      <div class="campo"><dt>Maior arquivo</dt><dd id="f-maior">–</dd></div>
      <div class="campo"><dt>Extensão pesada</dt><dd id="f-extensao">–</dd></div>
      <div class="campo"><dt>Média / arquivo</dt><dd id="f-media">–</dd></div>
      <div class="campo"><dt>Mediana</dt><dd id="f-mediana">–</dd></div>
    </dl>

    <div class="ficha-grade">
      <div>
        <h3>Expiração por extensão</h3>
        <div id="barras"></div>
      </div>
      <div>
        <h3>Maiores arquivos — ausculta</h3>
        <table>
          <thead><tr><th>Arquivo</th><th class="num">Bytes</th><th class="num">% do total</th></tr></thead>
          <tbody id="maiores"></tbody>
        </table>
      </div>
    </div>

    <div id="comparacao"></div>
  </section>

  <footer>Exame feito inteiramente nesta máquina: nenhum arquivo, caminho ou
  número sai daqui. Só a biblioteca padrão do Rust — sem rede, sem crates.</footer>
</main>

<script>
const $ = id => document.getElementById(id);
const fmt = n => Math.round(n).toLocaleString('pt-BR');
const pct = (v,casas) => v.toLocaleString('pt-BR',
  {minimumFractionDigits:casas,maximumFractionDigits:casas}) + '%';
const esc = s => String(s).replace(/[&<>"']/g,
  c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const semMovimento = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

function faixa(nota){
  if(nota>=85) return 'fôlego largo';
  if(nota>=65) return 'respirando bem';
  if(nota>=45) return 'respiração curta';
  if(nota>=25) return 'ofegante';
  return 'sem ar';
}

/* Ticks dos mostradores: arco de 240 graus, de -120 a +120. */
function montarTicks(grupo, rotulos){
  const NS = 'http://www.w3.org/2000/svg';
  rotulos.forEach((rotulo,i)=>{
    const fracao = rotulos.length === 1 ? 0 : i/(rotulos.length-1);
    const ang = (-120 + fracao*240) * Math.PI/180;
    const x1 = 100 + 66*Math.sin(ang), y1 = 100 - 66*Math.cos(ang);
    const x2 = 100 + 76*Math.sin(ang), y2 = 100 - 76*Math.cos(ang);
    const linha = document.createElementNS(NS,'line');
    linha.setAttribute('x1',x1); linha.setAttribute('y1',y1);
    linha.setAttribute('x2',x2); linha.setAttribute('y2',y2);
    linha.setAttribute('stroke','#1d4a3e'); linha.setAttribute('stroke-width','2.4');
    grupo.appendChild(linha);
    const texto = document.createElementNS(NS,'text');
    texto.setAttribute('x', 100 + 54*Math.sin(ang));
    texto.setAttribute('y', 104 - 54*Math.cos(ang));
    texto.setAttribute('text-anchor','middle');
    texto.setAttribute('font-family',"'Courier New',monospace");
    texto.setAttribute('font-size','11.5');
    texto.setAttribute('fill','#26332c');
    texto.textContent = rotulo;
    grupo.appendChild(texto);
  });
}
montarTicks($('ticks-nota'), ['0','20','40','60','80','100']);
montarTicks($('ticks-tamanho'), ['1K','10K','100K','1M','10M','100M','1G']);

function girarPonteiro(id, fracao){
  const f = Math.max(0, Math.min(1, fracao));
  $(id).style.transform = 'rotate(' + (-120 + f*240) + 'deg)';
}

/* Curva acumulada no papel milimétrico: x = arquivos do maior ao menor,
   y = % acumulado do peso. Área do gráfico: x 56..604, y 44..316. */
function pontosAcumulados(tamanhos, total){
  const ordenados = [...tamanhos].sort((a,b)=>b-a);
  const pontos = [[56,316]];
  let acumulado = 0;
  ordenados.forEach((tamanho,i)=>{
    acumulado += tamanho;
    const x = 56 + (i+1)/Math.max(1,ordenados.length)*548;
    const y = 316 - (total ? acumulado/total : 0)*272;
    pontos.push([x,y]);
  });
  return pontos;
}
function caminhoSuave(pontos){
  if(pontos.length < 3)
    return pontos.map((p,i)=>(i?'L':'M')+p[0].toFixed(1)+' '+p[1].toFixed(1)).join(' ');
  let d = 'M'+pontos[0][0].toFixed(1)+' '+pontos[0][1].toFixed(1);
  for(let i=0;i<pontos.length-1;i++){
    const p0 = pontos[Math.max(0,i-1)], p1 = pontos[i],
          p2 = pontos[i+1], p3 = pontos[Math.min(pontos.length-1,i+2)];
    const c1x = p1[0]+(p2[0]-p0[0])/6, c1y = p1[1]+(p2[1]-p0[1])/6;
    const c2x = p2[0]-(p3[0]-p1[0])/6, c2y = p2[1]-(p3[1]-p1[1])/6;
    d += ' C'+c1x.toFixed(1)+' '+c1y.toFixed(1)+' '+c2x.toFixed(1)+' '+
         c2y.toFixed(1)+' '+p2[0].toFixed(1)+' '+p2[1].toFixed(1);
  }
  return d;
}
function tracarCurva(m){
  const pontos = pontosAcumulados(m.arquivos.map(a=>a.tamanho), m.total_bytes);
  const d = caminhoSuave(pontos);
  const curva = $('curva');
  curva.setAttribute('d', d);
  $('area').setAttribute('d', d + ' L604 316 L56 316 Z');
  $('pontos').innerHTML = pontos.slice(1).map(p =>
    '<circle cx="'+p[0].toFixed(1)+'" cy="'+p[1].toFixed(1)+
    '" r="3.4" fill="#fdf8e7" stroke="#14506b" stroke-width="2"/>').join('');
  const ordenados = [...m.arquivos].sort((a,b)=>b.tamanho-a.tamanho);
  if(ordenados.length && m.total_bytes){
    const maior = ordenados[0];
    $('anotacao').textContent = '1º sopro: ' + maior.caminho.split('/').pop() +
      ' = ' + pct(maior.tamanho*100/m.total_bytes,2) + ' do peso';
    const meio = Math.ceil(ordenados.length/2);
    const metade = ordenados.slice(0,meio).reduce((s,a)=>s+a.tamanho,0);
    $('leitura-curva').textContent =
      'Leitura do traçado: o maior arquivo (' + maior.caminho + ') já ocupa ' +
      pct(maior.tamanho*100/m.total_bytes,2) + ' do projeto; os ' + meio +
      ' maiores somam ' + pct(metade*100/m.total_bytes,2) +
      '. Subida íngreme no começo = peso concentrado em poucos arquivos.';
  } else {
    $('anotacao').textContent = 'sem arquivos para traçar';
    $('leitura-curva').textContent = 'Nenhum arquivo nesta medição: a caneta fica na linha de base.';
  }
  /* A caneta desenha a curva; sem movimento, pousa direto no fim. */
  const caneta = $('caneta');
  const comprimento = curva.getTotalLength();
  if(semMovimento || !comprimento){
    curva.style.strokeDasharray = 'none';
    const fim = curva.getPointAtLength(comprimento);
    caneta.setAttribute('transform','translate('+fim.x+' '+fim.y+')');
    return;
  }
  curva.style.strokeDasharray = String(comprimento);
  curva.style.strokeDashoffset = String(comprimento);
  const inicio = performance.now(), duracao = 1100;
  function passo(agora){
    const t = Math.min(1,(agora-inicio)/duracao);
    const suave = 1-Math.pow(1-t,3);
    curva.style.strokeDashoffset = String(comprimento*(1-suave));
    const p = curva.getPointAtLength(comprimento*suave);
    caneta.setAttribute('transform','translate('+p.x+' '+p.y+')');
    if(t<1) requestAnimationFrame(passo);
  }
  requestAnimationFrame(passo);
}

function mostrarErro(msg){
  const e = $('erro');
  e.textContent = msg ? '⚠ ' + msg : '';
  e.style.display = msg ? 'block' : 'none';
}

function desenhar(m){
  mostrarErro('');
  $('comparacao').innerHTML = '';
  $('curva-retorno').style.display = 'none';
  $('origem').textContent = 'Paciente em exame: ' + m.raiz + ' · ' +
    fmt(m.total_bytes) + ' bytes em ' + fmt(m.total_arquivos) + ' arquivo(s).';
  const nota = m.nota_folego;
  $('nota').textContent = nota.toLocaleString('pt-BR',
    {minimumFractionDigits:1,maximumFractionDigits:1});
  $('faixa').textContent = faixa(nota);
  girarPonteiro('ponteiro-nota', nota/100);
  $('total').textContent = fmt(m.total_bytes) + ' B';
  $('total-detalhe').textContent = fmt(m.total_arquivos) + ' arquivo(s) · ' +
    fmt(m.diretorios) + ' diretório(s)';
  girarPonteiro('ponteiro-tamanho',
    m.total_bytes > 0 ? (Math.log10(m.total_bytes)-3)/6 : 0);
  tracarCurva(m);

  const ordenados = [...m.arquivos].sort((a,b)=>b.tamanho-a.tamanho);
  const tamanhos = ordenados.map(a=>a.tamanho);
  const mediana = tamanhos.length
    ? (tamanhos.length % 2
        ? tamanhos[(tamanhos.length-1)/2]
        : (tamanhos[tamanhos.length/2-1]+tamanhos[tamanhos.length/2])/2)
    : 0;
  $('f-raiz').textContent = m.raiz;
  $('f-diagnostico').textContent = faixa(nota) + ' — nota ' +
    nota.toLocaleString('pt-BR',{minimumFractionDigits:1,maximumFractionDigits:1}) + '/100';
  $('f-arquivos').textContent = fmt(m.total_arquivos);
  $('f-diretorios').textContent = fmt(m.diretorios);
  $('f-maior').textContent = ordenados.length
    ? ordenados[0].caminho + ' (' + fmt(ordenados[0].tamanho) + ' B)' : '—';
  $('f-extensao').textContent = m.por_extensao.length
    ? '.' + m.por_extensao[0].nome + ' (' + pct(m.por_extensao[0].percentual,2) + ')' : '—';
  $('f-media').textContent = m.total_arquivos
    ? fmt(m.total_bytes/m.total_arquivos) + ' B' : '—';
  $('f-mediana').textContent = fmt(mediana) + ' B';

  const maximo = m.por_extensao.length ? m.por_extensao[0].bytes : 1;
  $('barras').innerHTML = m.por_extensao.map(g =>
    '<div class="linha-tinta"><span>.' + esc(g.nome) + '</span>' +
    '<div class="trilho"><div class="tinta' + (g.percentual>=50?' alerta':'') +
    '" style="width:' + Math.max(1,g.bytes/maximo*100) + '%"></div></div>' +
    '<span>' + fmt(g.bytes) + ' B · ' + pct(g.percentual,2) + '</span></div>').join('')
    || '<p class="linha-tinta">sem extensões</p>';
  $('maiores').innerHTML = ordenados.slice(0,10).map(a =>
    '<tr><td>' + esc(a.caminho) + '</td><td class="num">' + fmt(a.tamanho) +
    '</td><td class="num">' +
    (m.total_bytes ? pct(a.tamanho*100/m.total_bytes,2) : '0,00%') +
    '</td></tr>').join('');
}

async function buscar(url){
  const r = await fetch(url);
  const dados = await r.json();
  if(!r.ok) throw new Error(dados.erro || ('HTTP ' + r.status));
  return dados;
}
$('exemplo').onclick = async () => {
  try{ desenhar(await buscar('/api/exemplo')); }
  catch(e){ mostrarErro(e.message); }
};
$('medir').onclick = async () => {
  const pasta = $('pasta').value.trim();
  if(!pasta){ mostrarErro('Informe o caminho de uma pasta desta máquina.'); return; }
  try{ desenhar(await buscar('/api/scan?pasta=' + encodeURIComponent(pasta))); }
  catch(e){ mostrarErro(e.message); }
};
$('pasta').addEventListener('keydown', e => {
  if(e.key === 'Enter') $('medir').click();
});
$('comparar').onclick = async () => {
  try{
    const c = await buscar('/api/comparar-exemplo');
    /* A caneta laranja traça o retorno sobre o mesmo papel. */
    const depois = c.mudancas.map(m=>m.depois).filter(t=>t>0);
    const retorno = $('curva-retorno');
    retorno.setAttribute('d',
      caminhoSuave(pontosAcumulados(depois, c.total_depois)));
    retorno.style.display = '';
    const linhas = c.mudancas.filter(m=>m.tipo!=='igual').map(m =>
      '<tr><td>' + esc(m.caminho) + '</td><td>' + esc(m.tipo) + '</td>' +
      '<td class="num">' + fmt(m.antes) + ' → ' + fmt(m.depois) + '</td>' +
      '<td class="num">' + (m.delta>0?'+':'') + fmt(m.delta) + '</td>' +
      '<td>' + (m.regressao ? '<span class="regressao">regressão</span>' : '') +
      '</td></tr>').join('');
    $('comparacao').innerHTML =
      '<div class="retorno"><h3>Retorno — um mês depois</h3>' +
      '<p class="resumo-retorno">Total: ' + fmt(c.total_antes) + ' → ' +
      fmt(c.total_depois) + ' bytes (' + (c.delta_total>0?'+':'') +
      fmt(c.delta_total) + ') · ' + c.regressoes +
      ' regressão(ões) — a curva laranja no papel é o novo traçado.</p>' +
      '<table><thead><tr><th>Arquivo</th><th>Mudança</th>' +
      '<th class="num">Bytes</th><th class="num">Variação</th><th></th></tr></thead>' +
      '<tbody>' + linhas + '</tbody></table></div>';
  }catch(e){ mostrarErro(e.message); }
};
buscar('/api/exemplo').then(desenhar).catch(e=>mostrarErro(e.message));
</script>
</body>
</html>
"##;

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn pagina_e_saude() {
        let pagina = tratar("GET", "/", "");
        assert_eq!(pagina.status, 200);
        assert!(pagina.tipo.starts_with("text/html"));
        assert!(pagina.corpo.contains("ARA 407 — Fôlego"));
        assert!(pagina.corpo.contains("Quanto ar o seu projeto respira"));
        let saude = tratar("GET", "/api/saude", "");
        assert_eq!(saude.status, 200);
        let v = analisar(&saude.corpo).unwrap();
        assert_eq!(v.get("ok"), Some(&Valor::Bool(true)));
        assert_eq!(v.get("porta").unwrap().como_u64(), Some(4070));
    }

    #[test]
    fn exemplo_pela_api() {
        let r = tratar("GET", "/api/exemplo", "");
        assert_eq!(r.status, 200);
        let v = analisar(&r.corpo).unwrap();
        assert_eq!(v.get("total_bytes").unwrap().como_u64(), Some(458240));
        assert_eq!(v.get("total_arquivos").unwrap().como_u64(), Some(10));
    }

    #[test]
    fn comparar_exemplo_pela_api() {
        let r = tratar("GET", "/api/comparar-exemplo", "");
        assert_eq!(r.status, 200);
        let v = analisar(&r.corpo).unwrap();
        assert_eq!(v.get("regressoes").unwrap().como_u64(), Some(3));
        assert_eq!(v.get("delta_total").unwrap().como_f64(), Some(1067008.0));
    }

    #[test]
    fn scan_sem_pasta_e_400() {
        assert_eq!(tratar("GET", "/api/scan", "").status, 400);
        assert_eq!(tratar("GET", "/api/scan?pasta=", "").status, 400);
        assert_eq!(
            tratar("GET", "/api/scan?pasta=%2Fnao%2Fexiste%2F407", "").status,
            400
        );
    }

    #[test]
    fn scan_de_pasta_real() {
        let base = std::env::temp_dir().join(format!("ara407-web-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("a.txt"), vec![b'x'; 64]).unwrap();
        let url = format!("/api/scan?pasta={}", base.to_string_lossy());
        let r = tratar("GET", &url, "");
        assert_eq!(r.status, 200);
        let v = analisar(&r.corpo).unwrap();
        assert_eq!(v.get("total_bytes").unwrap().como_u64(), Some(64));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn post_compare_valido_e_invalido() {
        let corpo = r#"{"antes":{"arquivos":[{"caminho":"a","tamanho":100}]},
                        "depois":{"arquivos":[{"caminho":"a","tamanho":2000}]}}"#;
        let r = tratar("POST", "/api/compare", corpo);
        assert_eq!(r.status, 200);
        let v = analisar(&r.corpo).unwrap();
        assert_eq!(v.get("regressoes").unwrap().como_u64(), Some(1));
        assert_eq!(tratar("POST", "/api/compare", "não é json").status, 400);
        assert_eq!(tratar("POST", "/api/compare", "{}").status, 400);
        assert_eq!(
            tratar("POST", "/api/compare", r#"{"antes":{},"depois":{}}"#).status,
            400
        );
    }

    #[test]
    fn rotas_desconhecidas_e_metodos() {
        assert_eq!(tratar("GET", "/nada", "").status, 404);
        assert_eq!(tratar("DELETE", "/api/exemplo", "").status, 405);
        assert_eq!(tratar("POST", "/", "").status, 405);
        assert_eq!(tratar("GET", "/api/compare", "").status, 405);
        assert_eq!(tratar("PUT", "/desconhecida", "").status, 404);
    }

    #[test]
    fn decodificacao_de_url() {
        assert_eq!(decodificar_url("%2Fhome%2Fvoce%2Fprojeto"), "/home/voce/projeto");
        assert_eq!(decodificar_url("minha+pasta"), "minha pasta");
        assert_eq!(decodificar_url("100%"), "100%");
        assert_eq!(
            parametro("a=1&pasta=%2Ftmp%2Fx&b=2", "pasta").as_deref(),
            Some("/tmp/x")
        );
        assert!(parametro("a=1", "pasta").is_none());
    }
}
