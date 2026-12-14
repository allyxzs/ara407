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

/// A página do espirômetro: papel, azul-petróleo, medidor de ar com
/// ponteiro, barras por extensão e tabela dos maiores arquivos.
/// Sem fontes externas, sem rede: tudo embutido neste texto.
pub fn pagina() -> &'static str {
    PAGINA
}

const PAGINA: &str = r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ARA 407 — Fôlego</title>
<style>
  :root{
    --papel:#f6f1e3; --folha:#fffdf4; --petroleo:#0f4c5c; --petroleo2:#2a7f8f;
    --tinta:#22303a; --suave:#7a7263; --alerta:#d97b2f; --linha:#d8cfb8;
  }
  *{box-sizing:border-box}
  body{margin:0;background:var(--papel);color:var(--tinta);
       font-family:Georgia,'Times New Roman',serif;padding:28px 18px 48px}
  .folha{max-width:920px;margin:0 auto;background:var(--folha);
         border:1.5px solid var(--petroleo);padding:30px 34px 36px;
         box-shadow:0 2px 0 rgba(15,76,92,.18)}
  header{display:flex;justify-content:space-between;align-items:flex-end;
         border-bottom:1px solid var(--linha);padding-bottom:14px;gap:16px;flex-wrap:wrap}
  h1{margin:0;font-size:34px;color:var(--petroleo);font-weight:normal}
  h1 small{display:block;font-size:16px;font-style:italic;color:var(--suave);margin-top:4px}
  .carimbo{font-family:ui-monospace,Menlo,monospace;font-size:12px;color:var(--petroleo);
           border:1px solid var(--petroleo);padding:6px 10px;transform:rotate(-2deg)}
  .controles{display:flex;gap:10px;flex-wrap:wrap;margin:20px 0 6px}
  .controles input{flex:1 1 280px;font-family:ui-monospace,Menlo,monospace;font-size:14px;
    padding:10px 12px;border:1px solid var(--linha);background:#fff;color:var(--tinta)}
  button{font-family:Georgia,serif;font-size:15px;padding:10px 18px;cursor:pointer;
    background:var(--petroleo);color:#fff;border:1px solid var(--petroleo)}
  button.secundario{background:transparent;color:var(--petroleo)}
  button:hover{background:var(--petroleo2);color:#fff}
  .resumo{display:grid;grid-template-columns:300px 1fr;gap:26px;margin-top:18px}
  @media(max-width:700px){.resumo{grid-template-columns:1fr}}
  .medidor{text-align:center}
  .nota{font-size:44px;color:var(--petroleo);line-height:1}
  .faixa{font-style:italic;color:var(--suave)}
  .numeros{display:grid;grid-template-columns:1fr 1fr;gap:12px}
  .cartao{border:1px solid var(--linha);padding:12px 14px;background:#fff}
  .cartao .rotulo{font-size:12px;letter-spacing:.08em;text-transform:uppercase;color:var(--suave)}
  .cartao .valor{font-family:ui-monospace,Menlo,monospace;font-size:21px;margin-top:4px}
  h2{font-size:20px;color:var(--petroleo);font-weight:normal;
     border-bottom:1px solid var(--linha);padding-bottom:6px;margin:30px 0 14px}
  .barra-linha{display:grid;grid-template-columns:120px 1fr 190px;gap:12px;
    align-items:center;margin:7px 0;font-family:ui-monospace,Menlo,monospace;font-size:13px}
  .trilho{background:#ece4cd;height:20px}
  .barra{height:20px;background:var(--petroleo)}
  .barra.alerta{background:var(--alerta)}
  table{width:100%;border-collapse:collapse;font-family:ui-monospace,Menlo,monospace;font-size:13px}
  th{text-align:left;color:var(--suave);font-weight:normal;border-bottom:1px solid var(--linha);
     padding:6px 8px}
  td{padding:6px 8px;border-bottom:1px dotted var(--linha)}
  td.num,th.num{text-align:right}
  .ponto{color:var(--alerta)}
  .aviso{font-style:italic;color:var(--suave)}
  #erro{color:#a33;display:none;font-style:italic}
  footer{margin-top:34px;border-top:1px solid var(--linha);padding-top:12px;
    font-size:13px;color:var(--suave);font-style:italic}
</style>
</head>
<body>
<div class="folha">
  <header>
    <h1>ARA 407 — Fôlego<small>Quanto ar o seu projeto respira</small></h1>
    <div class="carimbo">EXAME LOCAL · 127.0.0.1:4070</div>
  </header>

  <div class="controles">
    <input id="pasta" type="text" placeholder="caminho de uma pasta nesta máquina, ex.: /home/voce/projeto">
    <button id="medir">Medir pasta</button>
    <button id="exemplo" class="secundario">Ver o exemplo</button>
    <button id="comparar" class="secundario">Comparar exemplo</button>
  </div>
  <p id="erro"></p>
  <p class="aviso" id="origem">Mostrando o exemplo embutido, de tamanhos fixos.</p>

  <section class="resumo">
    <div class="medidor">
      <svg width="280" height="165" viewBox="0 0 280 165" role="img" aria-label="Medidor de fôlego">
        <path d="M 30 145 A 110 110 0 0 1 250 145" fill="none" stroke="#d8cfb8" stroke-width="16"/>
        <path id="arco" d="M 30 145 A 110 110 0 0 1 250 145" fill="none"
              stroke="#0f4c5c" stroke-width="16" stroke-dasharray="346" stroke-dashoffset="346"/>
        <line id="ponteiro" x1="140" y1="145" x2="140" y2="55" stroke="#d97b2f"
              stroke-width="3" transform="rotate(-90 140 145)"/>
        <circle cx="140" cy="145" r="7" fill="#0f4c5c"/>
        <text x="26" y="163" font-family="Georgia,serif" font-size="12" fill="#7a7263">sem ar</text>
        <text x="212" y="163" font-family="Georgia,serif" font-size="12" fill="#7a7263">fôlego largo</text>
      </svg>
      <div class="nota" id="nota">–</div>
      <div class="faixa" id="faixa">nota de fôlego</div>
    </div>
    <div class="numeros">
      <div class="cartao"><div class="rotulo">Total</div><div class="valor" id="total">–</div></div>
      <div class="cartao"><div class="rotulo">Arquivos</div><div class="valor" id="arquivos">–</div></div>
      <div class="cartao"><div class="rotulo">Maior arquivo</div><div class="valor" id="maior">–</div></div>
      <div class="cartao"><div class="rotulo">Extensão mais pesada</div><div class="valor" id="extensao">–</div></div>
    </div>
  </section>

  <h2>Ar por extensão</h2>
  <div id="barras"></div>

  <h2>Maiores arquivos</h2>
  <table><thead><tr><th>Arquivo</th><th class="num">Bytes</th><th class="num">% do total</th></tr></thead>
  <tbody id="maiores"></tbody></table>

  <div id="comparacao"></div>

  <footer>Exame feito inteiramente nesta máquina: nenhum arquivo, caminho ou
  número sai daqui. O Fôlego não usa rede nem crates externas — só a
  biblioteca padrão do Rust.</footer>
</div>

<script>
const $ = id => document.getElementById(id);
const fmt = n => n.toLocaleString('pt-BR');
function faixa(nota){
  if(nota>=85) return 'fôlego largo';
  if(nota>=65) return 'respirando bem';
  if(nota>=45) return 'respiração curta';
  if(nota>=25) return 'ofegante';
  return 'sem ar';
}
function mostrarErro(msg){
  const e = $('erro');
  e.textContent = msg || '';
  e.style.display = msg ? 'block' : 'none';
}
function desenhar(m){
  mostrarErro('');
  $('origem').textContent = 'Medição de ' + m.raiz + ' · ' + fmt(m.total_bytes) + ' bytes';
  const nota = m.nota_folego;
  $('nota').textContent = nota.toLocaleString('pt-BR',{minimumFractionDigits:1,maximumFractionDigits:1});
  $('faixa').textContent = faixa(nota);
  $('arco').style.strokeDashoffset = String(346 * (1 - nota/100));
  $('ponteiro').setAttribute('transform', 'rotate(' + (-90 + nota*1.8) + ' 140 145)');
  $('total').textContent = fmt(m.total_bytes) + ' B';
  $('arquivos').textContent = fmt(m.total_arquivos);
  const ordenados = [...m.arquivos].sort((a,b)=>b.tamanho-a.tamanho);
  $('maior').textContent = ordenados.length ? ordenados[0].caminho.split('/').pop() : '—';
  $('extensao').textContent = m.por_extensao.length ? '.' + m.por_extensao[0].nome : '—';
  const maximo = m.por_extensao.length ? m.por_extensao[0].bytes : 1;
  $('barras').innerHTML = m.por_extensao.map(g =>
    '<div class="barra-linha"><span>.' + g.nome + '</span>' +
    '<div class="trilho"><div class="barra' + (g.percentual>=50?' alerta':'') +
    '" style="width:' + Math.max(1, g.bytes/maximo*100) + '%"></div></div>' +
    '<span>' + fmt(g.bytes) + ' B · ' +
    g.percentual.toLocaleString('pt-BR',{minimumFractionDigits:2,maximumFractionDigits:2}) +
    '%</span></div>').join('');
  $('maiores').innerHTML = ordenados.slice(0,10).map(a =>
    '<tr><td>' + a.caminho + '</td><td class="num">' + fmt(a.tamanho) +
    '</td><td class="num">' +
    (m.total_bytes ? (a.tamanho*100/m.total_bytes).toLocaleString('pt-BR',
      {minimumFractionDigits:2,maximumFractionDigits:2}) : '0,00') +
    '%</td></tr>').join('');
}
async function buscar(url){
  const r = await fetch(url);
  const dados = await r.json();
  if(!r.ok) throw new Error(dados.erro || ('HTTP ' + r.status));
  return dados;
}
$('exemplo').onclick = async () => {
  try{ desenhar(await buscar('/api/exemplo')); $('comparacao').innerHTML=''; }
  catch(e){ mostrarErro(e.message); }
};
$('medir').onclick = async () => {
  const pasta = $('pasta').value.trim();
  if(!pasta){ mostrarErro('Informe o caminho de uma pasta desta máquina.'); return; }
  try{
    desenhar(await buscar('/api/scan?pasta=' + encodeURIComponent(pasta)));
    $('comparacao').innerHTML='';
  }catch(e){ mostrarErro(e.message); }
};
$('comparar').onclick = async () => {
  try{
    const c = await buscar('/api/comparar-exemplo');
    const linhas = c.mudancas.filter(m=>m.tipo!=='igual').map(m =>
      '<tr><td>' + m.caminho + '</td><td>' + m.tipo + '</td>' +
      '<td class="num">' + fmt(m.antes) + ' → ' + fmt(m.depois) + '</td>' +
      '<td class="num">' + (m.delta>0?'+':'') + fmt(m.delta) + '</td>' +
      '<td>' + (m.regressao ? '<span class="ponto">regressão</span>' : '') + '</td></tr>').join('');
    $('comparacao').innerHTML =
      '<h2>Comparação do exemplo — um mês depois</h2>' +
      '<p>Total: ' + fmt(c.total_antes) + ' → ' + fmt(c.total_depois) + ' bytes (' +
      (c.delta_total>0?'+':'') + fmt(c.delta_total) + ') · ' +
      c.regressoes + ' regressão(ões)</p>' +
      '<table><thead><tr><th>Arquivo</th><th>Mudança</th><th class="num">Bytes</th>' +
      '<th class="num">Variação</th><th></th></tr></thead><tbody>' + linhas + '</tbody></table>';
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
