//! JSON mínimo, escrito à mão só com a biblioteca padrão.
//!
//! O Fôlego não usa nenhuma crate externa, então o snapshot e a API web
//! precisam de um leitor/escritor JSON próprio. Este módulo implementa o
//! suficiente do RFC 8259: objetos, listas, textos (com escapes e `\uXXXX`,
//! incluindo pares de substituição), números, booleanos e `null`, com
//! mensagens de erro que apontam a posição do problema.

use std::collections::BTreeMap;
use std::fmt;

/// Valor JSON genérico. Objetos usam `BTreeMap` para a saída ser
/// determinística (chaves sempre em ordem alfabética).
#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Nulo,
    Bool(bool),
    Numero(f64),
    Texto(String),
    Lista(Vec<Valor>),
    Objeto(BTreeMap<String, Valor>),
}

impl Valor {
    pub fn objeto(pares: Vec<(&str, Valor)>) -> Valor {
        let mut mapa = BTreeMap::new();
        for (chave, valor) in pares {
            mapa.insert(chave.to_string(), valor);
        }
        Valor::Objeto(mapa)
    }

    pub fn texto(s: &str) -> Valor {
        Valor::Texto(s.to_string())
    }

    pub fn inteiro(n: u64) -> Valor {
        Valor::Numero(n as f64)
    }

    pub fn get(&self, chave: &str) -> Option<&Valor> {
        match self {
            Valor::Objeto(mapa) => mapa.get(chave),
            _ => None,
        }
    }

    pub fn como_texto(&self) -> Option<&str> {
        match self {
            Valor::Texto(s) => Some(s),
            _ => None,
        }
    }

    pub fn como_lista(&self) -> Option<&Vec<Valor>> {
        match self {
            Valor::Lista(l) => Some(l),
            _ => None,
        }
    }

    pub fn como_u64(&self) -> Option<u64> {
        match self {
            Valor::Numero(n) if *n >= 0.0 && n.fract() == 0.0 && *n <= u64::MAX as f64 => {
                Some(*n as u64)
            }
            _ => None,
        }
    }

    pub fn como_f64(&self) -> Option<f64> {
        match self {
            Valor::Numero(n) => Some(*n),
            _ => None,
        }
    }

    /// Serializa de forma compacta.
    pub fn para_texto(&self) -> String {
        let mut s = String::new();
        self.escrever(&mut s, None, 0);
        s
    }

    /// Serializa com indentação de dois espaços (formato do snapshot).
    pub fn para_texto_bonito(&self) -> String {
        let mut s = String::new();
        self.escrever(&mut s, Some(2), 0);
        s.push('\n');
        s
    }

    fn escrever(&self, s: &mut String, indent: Option<usize>, nivel: usize) {
        match self {
            Valor::Nulo => s.push_str("null"),
            Valor::Bool(true) => s.push_str("true"),
            Valor::Bool(false) => s.push_str("false"),
            Valor::Numero(n) => s.push_str(&formatar_numero(*n)),
            Valor::Texto(t) => escrever_texto(s, t),
            Valor::Lista(itens) => {
                if itens.is_empty() {
                    s.push_str("[]");
                    return;
                }
                s.push('[');
                for (i, item) in itens.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    if let Some(espacos) = indent {
                        s.push('\n');
                        s.push_str(&" ".repeat(espacos * (nivel + 1)));
                    }
                    item.escrever(s, indent, nivel + 1);
                }
                if let Some(espacos) = indent {
                    s.push('\n');
                    s.push_str(&" ".repeat(espacos * nivel));
                }
                s.push(']');
            }
            Valor::Objeto(mapa) => {
                if mapa.is_empty() {
                    s.push_str("{}");
                    return;
                }
                s.push('{');
                for (i, (chave, valor)) in mapa.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    if let Some(espacos) = indent {
                        s.push('\n');
                        s.push_str(&" ".repeat(espacos * (nivel + 1)));
                    }
                    escrever_texto(s, chave);
                    s.push(':');
                    if indent.is_some() {
                        s.push(' ');
                    }
                    valor.escrever(s, indent, nivel + 1);
                }
                if let Some(espacos) = indent {
                    s.push('\n');
                    s.push_str(&" ".repeat(espacos * nivel));
                }
                s.push('}');
            }
        }
    }
}

impl fmt::Display for Valor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.para_texto())
    }
}

/// Números inteiros saem sem casas; os demais com até 6 casas, sem zeros
/// à direita. Nunca emite `NaN`/`inf` (vira 0), que não são JSON válido.
fn formatar_numero(n: f64) -> String {
    if !n.is_finite() {
        return "0".to_string();
    }
    if n.fract() == 0.0 && n.abs() < 9.007_199_254_740_992e15 {
        return format!("{}", n as i64);
    }
    let mut texto = format!("{:.6}", n);
    while texto.ends_with('0') {
        texto.pop();
    }
    if texto.ends_with('.') {
        texto.pop();
    }
    texto
}

fn escrever_texto(s: &mut String, texto: &str) {
    s.push('"');
    for c in texto.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            c if (c as u32) < 0x20 => s.push_str(&format!("\\u{:04x}", c as u32)),
            c => s.push(c),
        }
    }
    s.push('"');
}

/// Escapa um texto para uso dentro de JSON/HTML conforme o contexto.
/// Aqui: escape JSON sem as aspas externas.
pub fn escapar(texto: &str) -> String {
    let mut s = String::new();
    escrever_texto(&mut s, texto);
    s[1..s.len() - 1].to_string()
}

/// Analisa um documento JSON completo; lixo após o valor é erro.
pub fn analisar(entrada: &str) -> Result<Valor, String> {
    let mut leitor = Leitor {
        bytes: entrada.as_bytes(),
        pos: 0,
    };
    leitor.pular_espacos();
    let valor = leitor.valor()?;
    leitor.pular_espacos();
    if leitor.pos != leitor.bytes.len() {
        return Err(format!(
            "conteúdo inesperado após o JSON na posição {}",
            leitor.pos
        ));
    }
    Ok(valor)
}

struct Leitor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Leitor<'a> {
    fn erro(&self, mensagem: &str) -> String {
        format!("JSON inválido na posição {}: {}", self.pos, mensagem)
    }

    fn pular_espacos(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }

    fn espiar(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn esperar(&mut self, esperado: u8) -> Result<(), String> {
        if self.espiar() == Some(esperado) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.erro(&format!("esperava '{}'", esperado as char)))
        }
    }

    fn literal(&mut self, palavra: &str, valor: Valor) -> Result<Valor, String> {
        if self.bytes[self.pos..].starts_with(palavra.as_bytes()) {
            self.pos += palavra.len();
            Ok(valor)
        } else {
            Err(self.erro(&format!("esperava {}", palavra)))
        }
    }

    fn valor(&mut self) -> Result<Valor, String> {
        self.pular_espacos();
        match self.espiar() {
            Some(b'{') => self.objeto(),
            Some(b'[') => self.lista(),
            Some(b'"') => Ok(Valor::Texto(self.texto()?)),
            Some(b't') => self.literal("true", Valor::Bool(true)),
            Some(b'f') => self.literal("false", Valor::Bool(false)),
            Some(b'n') => self.literal("null", Valor::Nulo),
            Some(b'-') | Some(b'0'..=b'9') => self.numero(),
            _ => Err(self.erro("valor inesperado")),
        }
    }

    fn objeto(&mut self) -> Result<Valor, String> {
        self.esperar(b'{')?;
        let mut mapa = BTreeMap::new();
        self.pular_espacos();
        if self.espiar() == Some(b'}') {
            self.pos += 1;
            return Ok(Valor::Objeto(mapa));
        }
        loop {
            self.pular_espacos();
            let chave = self.texto()?;
            self.pular_espacos();
            self.esperar(b':')?;
            let valor = self.valor()?;
            mapa.insert(chave, valor);
            self.pular_espacos();
            match self.espiar() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Valor::Objeto(mapa));
                }
                _ => return Err(self.erro("esperava ',' ou '}'")),
            }
        }
    }

    fn lista(&mut self) -> Result<Valor, String> {
        self.esperar(b'[')?;
        let mut itens = Vec::new();
        self.pular_espacos();
        if self.espiar() == Some(b']') {
            self.pos += 1;
            return Ok(Valor::Lista(itens));
        }
        loop {
            itens.push(self.valor()?);
            self.pular_espacos();
            match self.espiar() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Valor::Lista(itens));
                }
                _ => return Err(self.erro("esperava ',' ou ']'")),
            }
        }
    }

    fn texto(&mut self) -> Result<String, String> {
        self.esperar(b'"')?;
        let mut saida = String::new();
        loop {
            let byte = self.espiar().ok_or_else(|| self.erro("texto sem fechar"))?;
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(saida);
                }
                b'\\' => {
                    self.pos += 1;
                    let escape = self.espiar().ok_or_else(|| self.erro("escape incompleto"))?;
                    self.pos += 1;
                    match escape {
                        b'"' => saida.push('"'),
                        b'\\' => saida.push('\\'),
                        b'/' => saida.push('/'),
                        b'b' => saida.push('\u{0008}'),
                        b'f' => saida.push('\u{000c}'),
                        b'n' => saida.push('\n'),
                        b'r' => saida.push('\r'),
                        b't' => saida.push('\t'),
                        b'u' => {
                            let codigo = self.hex4()?;
                            if (0xD800..0xDC00).contains(&codigo) {
                                // Par de substituição: espera \uDC00–\uDFFF.
                                if self.espiar() == Some(b'\\') {
                                    self.pos += 1;
                                    self.esperar(b'u')?;
                                    let baixo = self.hex4()?;
                                    let combinado =
                                        0x10000 + ((codigo - 0xD800) << 10) + (baixo - 0xDC00);
                                    saida.push(
                                        char::from_u32(combinado)
                                            .ok_or_else(|| self.erro("par \\u inválido"))?,
                                    );
                                } else {
                                    return Err(self.erro("par de substituição incompleto"));
                                }
                            } else {
                                saida.push(
                                    char::from_u32(codigo)
                                        .ok_or_else(|| self.erro("código \\u inválido"))?,
                                );
                            }
                        }
                        _ => return Err(self.erro("escape desconhecido")),
                    }
                }
                _ => {
                    // Copia um caractere UTF-8 inteiro.
                    let resto = &self.bytes[self.pos..];
                    let texto = std::str::from_utf8(resto)
                        .map_err(|_| self.erro("UTF-8 inválido"))?;
                    let c = texto
                        .chars()
                        .next()
                        .ok_or_else(|| self.erro("texto sem fechar"))?;
                    if (c as u32) < 0x20 {
                        return Err(self.erro("caractere de controle sem escape"));
                    }
                    saida.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err(self.erro("\\u incompleto"));
        }
        let trecho = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|_| self.erro("\\u inválido"))?;
        let valor =
            u32::from_str_radix(trecho, 16).map_err(|_| self.erro("\\u inválido"))?;
        self.pos += 4;
        Ok(valor)
    }

    fn numero(&mut self) -> Result<Valor, String> {
        let inicio = self.pos;
        if self.espiar() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.espiar(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.espiar() == Some(b'.') {
            self.pos += 1;
            while matches!(self.espiar(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.espiar(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.espiar(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            while matches!(self.espiar(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let trecho = std::str::from_utf8(&self.bytes[inicio..self.pos])
            .map_err(|_| self.erro("número inválido"))?;
        trecho
            .parse::<f64>()
            .map(Valor::Numero)
            .map_err(|_| self.erro("número inválido"))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn analisa_tipos_basicos() {
        assert_eq!(analisar("null").unwrap(), Valor::Nulo);
        assert_eq!(analisar("true").unwrap(), Valor::Bool(true));
        assert_eq!(analisar("false").unwrap(), Valor::Bool(false));
        assert_eq!(analisar("42").unwrap(), Valor::Numero(42.0));
        assert_eq!(analisar("-1.5e2").unwrap(), Valor::Numero(-150.0));
        assert_eq!(
            analisar("\"olá\"").unwrap(),
            Valor::Texto("olá".to_string())
        );
    }

    #[test]
    fn analisa_aninhado_e_acessa() {
        let v = analisar(r#"{"a":[1,2,{"b":"c"}],"d":null}"#).unwrap();
        assert_eq!(v.get("a").unwrap().como_lista().unwrap().len(), 3);
        assert_eq!(
            v.get("a").unwrap().como_lista().unwrap()[2]
                .get("b")
                .unwrap()
                .como_texto(),
            Some("c")
        );
        assert_eq!(v.get("d"), Some(&Valor::Nulo));
        assert!(v.get("inexistente").is_none());
    }

    #[test]
    fn escapes_e_unicode() {
        let v = analisar(r#""a\nb\"c\\dA😀""#).unwrap();
        assert_eq!(v.como_texto(), Some("a\nb\"c\\dA😀"));
        let emoji = analisar(r#""\ud83d\ude00""#).unwrap();
        assert_eq!(emoji.como_texto(), Some("😀"));
    }

    #[test]
    fn serializa_deterministico() {
        let v = Valor::objeto(vec![
            ("z", Valor::inteiro(1)),
            ("a", Valor::texto("x\ny")),
            ("m", Valor::Lista(vec![Valor::Bool(true), Valor::Nulo])),
        ]);
        assert_eq!(v.para_texto(), r#"{"a":"x\ny","m":[true,null],"z":1}"#);
        let bonito = v.para_texto_bonito();
        assert!(bonito.starts_with("{\n  \"a\":"));
        assert!(bonito.ends_with("}\n"));
        // Ida e volta preserva o valor.
        assert_eq!(analisar(&v.para_texto()).unwrap(), v);
        assert_eq!(analisar(&bonito).unwrap(), v);
    }

    #[test]
    fn numeros_formatados() {
        assert_eq!(Valor::Numero(458240.0).para_texto(), "458240");
        assert_eq!(Valor::Numero(53.625).para_texto(), "53.625");
        assert_eq!(Valor::Numero(f64::NAN).para_texto(), "0");
        assert_eq!(Valor::inteiro(7).como_u64(), Some(7));
        assert_eq!(Valor::Numero(-1.0).como_u64(), None);
        assert_eq!(Valor::Numero(1.5).como_u64(), None);
    }

    #[test]
    fn rejeita_invalidos() {
        for entrada in ["", "{", "[1,]", "{\"a\":}", "\"sem fechar", "tru", "1 2", "{'a':1}"] {
            assert!(analisar(entrada).is_err(), "deveria falhar: {:?}", entrada);
        }
    }

    #[test]
    fn vazio_e_espacos() {
        assert_eq!(analisar("  [ ] ").unwrap(), Valor::Lista(vec![]));
        assert_eq!(analisar("{}").unwrap().para_texto(), "{}");
        assert_eq!(escapar("a\"b"), "a\\\"b");
    }
}
