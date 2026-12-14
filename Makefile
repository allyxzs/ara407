# ARA 407 — Fôlego

.PHONY: build test demo serve grafico check clean

build:
	cargo build --release

test:
	cargo test

demo: build
	./bin/ara407 demo

serve: build
	./bin/ara407 serve

grafico: build
	./bin/ara407 grafico grafico.svg

check: test grafico
	./bin/ara407 grafico /tmp/grafico-407.svg
	diff grafico.svg /tmp/grafico-407.svg

clean:
	cargo clean
