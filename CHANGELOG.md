# Changelog

Todas as mudanças relevantes do ARA 407 — Fôlego são registradas aqui.
O formato segue o [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/)
e o versionamento é o [SemVer](https://semver.org/lang/pt-BR/).

## [0.1.0] - 2026-12-14

### Adicionado

- Medição local de pastas em Rust, só com a biblioteca padrão e zero
  crates externas: total, média, mediana, peso por extensão e por
  diretório de topo, maiores arquivos e pontos quentes.
- Nota de fôlego de 0 a 100 (concentração + peso absoluto em escala
  logarítmica), com faixas de *fôlego largo* a *sem ar*.
- Comandos `demo`, `scan`, `snapshot`, `compare`, `serve`, `grafico`
  e `help` pelo lançador `bin/ara407`.
- Snapshot em JSON local e comparação entre duas medições, com
  regressões marcadas (crescimento ≥ 512 bytes e ≥ 10%, ou arquivo
  novo ≥ 4 KiB).
- Analisador e escritor JSON próprios (`src/json.rs`), sem dependências.
- Interface web do espirômetro em `127.0.0.1:4070` (papel e
  azul-petróleo), com API JSON e status 200/400/404/405.
- Exemplo embutido de tamanhos fixos (458.240 bytes) para demonstração
  determinística, `grafico.svg` gerado pelo código e conferido byte a
  byte no CI, `assets/demo.gif` e `assets/print.png` em 820×460.
- 48 testes (`cargo test`), Makefile, CI em Ubuntu 24.04 e licença MIT.
