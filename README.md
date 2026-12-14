![ARA 407 — Fôlego em ação: a caneta traça a curva no papel milimétrico, os ponteiros dos mostradores sobem até 67,8 e o carimbo marca 3 regressões no retorno](assets/demo.gif)

<p align="center">
  <img src="assets/logo.svg" alt="Logo do ARA 407 — Fôlego: mostrador analógico redondo em verde-menta e creme, com o traçado no papel milimétrico" width="150">
</p>

<h1 align="center">ARA 407 — Fôlego</h1>

<p align="center"><em>Quanto ar o seu projeto respira</em></p>

<p align="center">
  Medidor local de tamanho de pastas, em Rust só com a biblioteca padrão —
  <strong>zero crates externas, zero rede</strong>. Família ARA 4xx: ferramentas
  de desenvolvimento que rodam na sua máquina e não mandam código para a nuvem.
</p>

![Interface do Fôlego: espirômetro de consultório anos 50 em verde-menta e creme — papel milimétrico com o traçado da caneta, dois mostradores analógicos (nota 67,8 e 458.240 B) e ficha clínica carimbada](assets/print.png)

## A interface: um espirômetro de consultório

A página local (`bin/ara407 serve`) é um aparelho de consultório dos anos
50, em verde-menta e creme: gabinete esmaltado com parafusos, placa de
identificação e botões de baquelite. No **tambor de papel milimétrico**
(grade fina verde, grade grossa laranja), a caneta traça o **peso
acumulado dos arquivos, do maior para o menor** — subida íngreme no
começo significa projeto concentrado em poucos arquivos; no retorno, a
caneta laranja desenha a nova curva sobre o mesmo papel. Ao lado, **dois
mostradores analógicos redondos** com ponteiro: a nota de fôlego (0–100)
e o tamanho total em escala logarítmica (1 KB a 1 GB). Embaixo, a
**ficha clínica datilografada e carimbada** ("EXAME LOCAL · SEM REDE")
traz paciente, diagnóstico, média, mediana, a expiração por extensão e
a ausculta dos maiores arquivos.

## O que ele mede

Aponte o Fôlego para uma pasta e ele responde, sem sair da máquina:

- **Total** em bytes e em formato humano, número de arquivos e diretórios,
  média e mediana por arquivo;
- **Peso por extensão** e **por diretório de topo**, com percentual de cada um;
- **Maiores arquivos** (top 10) e o maior de todos, com a fatia do total;
- **Pontos quentes** (*hotspots*), por regras simples e explicáveis:
  arquivo sozinho com 25% ou mais do total, extensão com 50% ou mais,
  diretório com 60% ou mais, ou qualquer arquivo de 10 MiB ou mais;
- **Nota de fôlego** de 0 a 100, que desconta a concentração no maior
  arquivo e o peso absoluto (em escala logarítmica): de *fôlego largo*
  a *sem ar*;
- **Snapshot** da medição em JSON local, para guardar e comparar depois;
- **Comparação** entre dois snapshots: o que nasceu, sumiu, cresceu ou
  encolheu, com variação absoluta e percentual — e as **regressões**
  marcadas (arquivo que cresceu 512 bytes ou mais **e** 10% ou mais,
  ou arquivo novo de 4 KiB ou mais).

A varredura é recursiva, pula o diretório `.git` (histórico, não projeto)
e nunca segue links simbólicos, para não entrar em laço.

## Valores reais do exemplo embutido

O `demo` usa um exemplo de tamanhos fixos, igual em qualquer máquina:

| Medida | Valor |
|---|---|
| Total | 458.240 bytes (447,50 KiB) em 10 arquivos, 5 diretórios |
| Nota de fôlego | 67,8/100 — *respirando bem* |
| Maior arquivo | `assets/demo.gif` — 245.760 bytes (53,63% do total) |
| Extensão mais pesada | `.gif` — 245.760 bytes (53,63%) |
| Diretório mais pesado | `assets/` — 378.880 bytes (82,68%) |
| Pontos quentes | 4 (`assets/`, `.gif`, `assets/demo.gif`, `assets/print.png`) |
| Um mês depois | 1.525.248 bytes (+1.067.008, +232,85%) |
| Regressões na comparação | 3 (`video.mp4` novo de 1.048.576 bytes, `demo.gif` +20,00%, `README.md` +25,00%) |

![Folha de exame do exemplo, gerada pelo próprio código: traçado no papel milimétrico, mostradores de nota e tamanho e carimbo](grafico.svg)

## Como rodar

Requer apenas `cargo`/`rustc` do sistema. Nenhuma dependência é baixada:
o `Cargo.toml` não declara crate alguma.

```sh
# demonstração determinística com o exemplo embutido
bin/ara407 demo

# medir uma pasta de verdade
bin/ara407 scan ~/meu-projeto

# guardar um snapshot e comparar depois
bin/ara407 snapshot ~/meu-projeto antes.json
# ... semanas depois ...
bin/ara407 snapshot ~/meu-projeto depois.json
bin/ara407 compare antes.json depois.json

# interface web local (espirômetro de consultório)
bin/ara407 serve
# abra http://127.0.0.1:4070

# regenerar o grafico.svg
bin/ara407 grafico

bin/ara407 help
```

O lançador `bin/ara407` usa `target/release/ara407` se ele já existir;
senão compila e roda com `cargo run --release`. Também há um `Makefile`
com `make build`, `make test`, `make demo`, `make serve`, `make grafico`,
`make check` e `make clean`.

## Privacidade

- Tudo roda **localmente**: a medição lê a pasta que você indicar e o
  snapshot é um arquivo JSON gravado onde você mandar.
- O servidor web escuta **somente em `127.0.0.1:4070`** — não é
  acessível pela rede e não faz nenhuma chamada externa.
- Sem telemetria, sem contas, sem nuvem: não há código de rede além do
  servidor local em `std::net`.

## API local

Com `bin/ara407 serve` no ar:

| Método e rota | Resposta |
|---|---|
| `GET /` | página do espirômetro de consultório (HTML embutido) |
| `GET /api/saude` | `{"ferramenta":"ara407-folego","ok":true,"porta":4070,...}` |
| `GET /api/exemplo` | medição do exemplo embutido em JSON |
| `GET /api/scan?pasta=<caminho>` | medição de uma pasta local em JSON |
| `GET /api/comparar-exemplo` | comparação antes/depois do exemplo |
| `POST /api/compare` | corpo `{"antes":<snapshot>,"depois":<snapshot>}` → comparação |

Status: `200` sucesso, `400` entrada inválida (pasta ausente, JSON
quebrado, snapshot sem `arquivos`), `404` rota desconhecida,
`405` método não permitido na rota. O JSON é lido e escrito por um
analisador próprio (`src/json.rs`), sem crates.

Um snapshot tem esta cara (resumido):

```json
{
  "arquivos": [
    {"caminho": "assets/demo.gif", "extensao": "gif", "tamanho": 245760}
  ],
  "ferramenta": "ara407-folego",
  "nota_folego": 67.82,
  "raiz": "exemplo-embutido",
  "total_arquivos": 10,
  "total_bytes": 458240,
  "versao": 1
}
```

## Testes

```sh
cargo test
```

São **48 testes** (41 unitários + 7 de integração que exercitam o
binário), com dezenas de asserções sobre agregações, pontos quentes,
limiares de regressão, ida e volta do snapshot, o analisador JSON,
as rotas e status da API, e as âncoras do exemplo (458.240 bytes,
53,63%, 3 regressões). O CI (`.github/workflows/ci.yml`, Ubuntu 24.04)
roda `cargo test`, compila em release, executa o `demo` e confere o
`grafico.svg` regenerado **byte a byte** contra o versionado.

## Estrutura

```
ara407/
├── bin/ara407              lançador (usa o release ou compila com cargo)
├── Cargo.toml              pacote sem nenhuma dependência
├── src/
│   ├── main.rs             linha de comando (demo/scan/snapshot/compare/serve/grafico/help)
│   ├── lib.rs              constantes e módulos
│   ├── nucleo.rs           varredura, agregações, pontos quentes, nota de fôlego
│   ├── snapshot.rs         snapshot JSON e comparação com regressões
│   ├── json.rs             JSON mínimo próprio (leitura e escrita)
│   ├── exemplo.rs          exemplo embutido de tamanhos fixos
│   ├── grafico.rs          grafico.svg: folha de exame gerada pelo código
│   └── web.rs              servidor HTTP em std::net + espirômetro de consultório
├── tests/integracao.rs     testes de ponta a ponta pelo binário
├── assets/                 logo.svg, print.png e demo.gif (820×460)
├── grafico.svg             gráfico do exemplo, conferido no CI
├── Makefile
└── LICENSE                 MIT
```

## Limitações

- Mede **tamanho em disco dos arquivos** (bytes lógicos), não blocos
  alocados, nem tempo de build/execução — desempenho aqui é peso e
  concentração, não cronômetro.
- Não segue links simbólicos e pula `.git`; itens ilegíveis são
  contados como ignorados em vez de abortar a medição.
- A comparação casa arquivos pelo caminho relativo: renomear aparece
  como um removido + um novo.
- O servidor local é mínimo e sequencial (uma conexão por vez), feito
  para uso pessoal em `127.0.0.1`, não para exposição pública.
- Tamanhos são guardados em `f64` no JSON; acima de 2<sup>53</sup> bytes
  a precisão cairia — bem além de qualquer pasta real.

## Licença

MIT — veja [LICENSE](LICENSE). Copyright (c) 2026 allyxzs.
