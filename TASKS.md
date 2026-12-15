# aif-rust: lista de tarefas

Porte do `aif-starter` (`D:\Projetos\ai-first\aif-starter`, versão 0.1.2) para Rust.

**Premissa:** o `aif-rust` é o AIF para projetos escritos em Rust (CLI `aif` em Rust, verificando código Rust). Não é uma reescrita em Rust de um verificador de Python.

## Fase 0: decisões

Registro em [docs/decisions.md](docs/decisions.md).

- [x] Confirmar a premissa acima.
- [x] Layout: `domain`, `ports` e `adapters` como crates separadas.
- [x] Contratos: proc-macro própria.
- [x] Destino de cada regra (rustc, clippy, própria ou descartada).

## Fase 1: esqueleto

- [x] Rust no WSL: 1.98.1 com clippy e rustfmt (ver [docs/decisions.md](docs/decisions.md)).
- [x] Validar as decisões num protótipo: macro `contract`, `clippy.toml` por crate e teste `proptest` gerado.
- [x] Criar o workspace (`aif`, `aif-cli`, `aif-core`, `aif-macros`) e `git init` (sem commit).
- [x] Ler o `aif.toml` (camadas, limites, capacidades, imports e chamadas proibidas).
- [x] CLI com `--json` e `--root` (por enquanto só `aif config`).
- [x] Formato de erro igual ao atual: `stage`, `rule`, `file`, `line`, `cause`, `suggestion`.

## Fase 2: `aif check` mínimo

- [x] Estágio de estilo: `cargo fmt --check` e `cargo clippy`.
- [x] Estágio de tipos: `cargo check`, com os diagnósticos convertidos para o formato AIF.
- [x] Estágio de testes: `cargo test`, com as falhas estruturadas.
- [x] Comando `aif fix` (`cargo fmt` e correções seguras do clippy).
- [x] Exemplo da transferência de dinheiro (domain, ports, adapter SQLite) passando no `aif check`.

## Fase 3: regras (clippy e análise com `syn`)

- [x] Pureza do domínio: proibir `std::fs`, `std::net`, `std::process`, `std::env`, leitura de relógio e dependências com I/O.
- [x] `@contract` obrigatório em função pública do domínio (AIF002).
- [x] Efeitos declarados conferem com os traits recebidos (AIF008, AIF009).
- [x] Camadas de entrada não importam adapters fora dos composition roots (AIF016).
- [x] Limites de linhas por arquivo e função, com aviso em 90% (AIF005).
- [x] Proibir `unwrap`, `expect`, `panic!`, `unsafe` e estado global mutável no domínio.

## Fase 4: contratos e fuzzing

- [x] Macro `contract` com pré e pós-condições verificadas em execução.
- [x] Gerar testes `proptest` para cada contrato sem efeitos (CON001-CON005).
- [x] Contraexemplo estruturado no JSON.
- [x] Cache de fuzz por crate e `aif fuzz --report`.

## Fase 5: fluxo do agente

- [x] `aif index` (símbolos, assinaturas, contratos).
- [x] `aif intent new|list|commit-msg`, com conferência de escopo (INT001-INT006) e hooks de git.
- [x] `aif agents` gerando `AGENTS.md`, `CLAUDE.md` e regras do Cursor (AGT001).
- [x] `aif patch FILE SYMBOL` com rollback se o lint falhar.

## Fase 6: acabamento

- [ ] `aif init` com perfis `web-api` e `cli`.
- [ ] `aif check --changed`, `--background` e `aif status`.
- [ ] `aif stats` (histórico de execuções).
- [ ] `aif upgrade`.
- [ ] `aif docs` (DOC001-DOC004).
- [ ] README, documentação, CI e CHANGELOG.
