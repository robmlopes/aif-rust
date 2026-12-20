# Decisões da Fase 0

Ambiente: o projeto roda no WSL (Ubuntu 24.04), em `/mnt/d/Projetos/aif-rust`.

O Rust 1.98.1 (com clippy e rustfmt) está instalado em `/root/.rustup` e fora do `PATH` do usuário `robson`. Para usar sem root:

```bash
export PATH=/root/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin:$PATH
```

Protótipo compilado e testado (ver "Validação" no fim).
## 1. Escopo

O `aif-rust` é o AIF para projetos escritos em Rust.

## 2. Layout

Ferramenta:

| Crate | Conteúdo |
|---|---|
| `aif` | o que o projeto do usuário importa: reexporta `contract` e define `ContractViolation` |
| `aif-macros` | a proc-macro `contract` (crate de proc-macro só exporta macros, por isso é separada) |
| `aif-core` | configuração, regras, índice e intents |
| `aif-cli` | o binário `aif` |

Projeto gerado: um workspace com `crates/domain`, `crates/ports` e `crates/adapters`.

- `domain` depende de `ports`.
- `adapters` depende de `ports` e `domain`.
- As camadas de entrada (`web`, `cli`) usam `adapters` apenas nos composition roots.

Crates separadas fazem o compilador impedir que `domain` importe `adapters` ou dependências não declaradas. Elas **não** impedem o uso de `std::fs`, `std::net` etc.; isso fica com o clippy (seção 4).

## 3. Contratos

Proc-macro própria, porque precisamos dos efeitos declarados e dos metadados para o fuzzing.

```rust
#[aif::contract(
    requires = amount > Decimal::ZERO && source.balance >= amount,
    ensures = |r| r.source.balance + r.target.balance == source.balance + target.balance,
    effects(),
)]
pub fn transfer(source: Account, target: Account, amount: Decimal) -> TransferResult
```

- A violação gera `panic` com `AIF_CONTRACT {json}`, o mesmo protocolo do Python.
- `AIF_CONTRACTS=off` desliga a verificação.
- Argumentos usados em `ensures` precisam de `Clone` (a função pode consumi-los) e de `Debug` (contraexemplo).
- Capacidades são traits de `ports` recebidas como parâmetro (`db: &mut dyn DbWrite`).
- Para contratos sem efeitos, a macro gera um teste `proptest`. Os tipos precisam de `Arbitrary` ou de `strategy(param = ...)`.

## 4. Regras

| Regra | Destino em Rust |
|---|---|
| AIF001 import proibido no domínio | clippy `disallowed_types` / `disallowed_methods`, com `clippy.toml` por crate |
| AIF002 função pública sem contrato | regra própria |
| AIF003 tipos ausentes | rustc |
| AIF004 captura genérica de erro | adaptada: proibir descarte de erro, `unwrap`, `expect` e `panic!` (lints do clippy) |
| AIF005 limite de linhas | regra própria (por arquivo, função e camada) |
| AIF006 nome inventado | rustc |
| AIF007 `global` | regra própria: `static mut`, `thread_local!` e `static` com mutabilidade interior |
| AIF008 efeito não definido | regra própria |
| AIF009 efeitos diferentes das capacidades | regra própria |
| AIF010 chamada proibida | clippy `disallowed_methods` / `disallowed_macros` |
| AIF011 domínio importa camada de efeitos | compilador (dependências entre crates) e conferência do `Cargo.toml` |
| AIF012 membro inexistente | rustc |
| AIF013 despacho dinâmico | descartada: chamadas são tipadas em compilação |
| AIF014 pacote não declarado | rustc; lista permitida de dependências do `domain` conferida no `Cargo.toml` |
| AIF015 símbolo inexistente em dependência | rustc |
| AIF016 entrada importa adapter | regra própria |
| CON001, CON002, CON004 | `proptest` |
| CON003, CON005 | viram erros de compilação, convertidos para o formato AIF |
| INT001-INT006, AGT001 | portadas sem mudança |
| DOC001-DOC004 | portadas na Fase 6 |

Além disso, as crates geradas usam `#![forbid(unsafe_code)]`.

## 5. Configuração

- O `aif.toml` mantém a tabela `[aif]`. No lugar de `forbidden_imports` e `forbidden_calls` entram `forbidden_types`, `forbidden_methods` e `forbidden_macros`, que correspondem às listas do clippy.
- Chave desconhecida ou valor inválido é erro `CFG001` (`stage: "config"`), com a linha quando disponível.
- Opções de fuzzing, intents, histórico e paralelismo entram junto com as fases que as usam.

## 6. `aif check`

- Ordem: `format` (`cargo fmt`), `types` (`cargo check`), `lint` (regras AIF), `style` (clippy com `-D warnings`) e `tests` (`cargo test`). Cada estágio só roda se o anterior passar.
- O clippy vem depois dos tipos para que um erro de compilação apareça como `types`.
- O `cargo test` estável não tem saída em JSON: o `aif` lê o texto. Falhas de contrato trazem `kind`, `function` e `counterexample`; os códigos CON entram na Fase 4.
- `examples/transfer` é um workspace próprio, como um projeto de usuário.

## Validação (protótipo)

Testes, `clippy -D warnings` e `fmt --check` passam. Numa cópia temporária:

- o clippy barrou `println!`, `SystemTime::now` e `std::fs::read_to_string` no domínio;
- o `proptest` gerado achou um erro inserido de propósito na transferência, com contraexemplo.

O que o protótipo mostrou:

- O `proptest` imprime um `AIF_CONTRACT` a cada passo da redução; o `aif` deve usar o **último**, que é o menor.
- A lista do `clippy.toml` é uma lista de proibidos, e a do protótipo é parcial (`std::fs::write`, por exemplo, não está). A Fase 3 precisa gerar a lista completa.
- A macro ainda não aceita métodos nem padrões como parâmetro. O fuzzing não gera parâmetros por referência, e retorno `impl Trait` não compila.
- O crate que usa contratos precisa de `proptest` em `dev-dependencies`.
- O alvo de compilação fica em `~/.cache/aif-rust-target` (`CARGO_TARGET_DIR`), fora de `/mnt/d`.

## 7. Regras AIF (estágio `lint`)

Primeiro a análise com `syn` (AIF001, 002, 005, 007, 008, 009, 011, 014, 016). Se ela passar, o clippy roda só nas crates puras, com um `clippy.toml` gerado em `.aif/cache/clippy` a partir do `aif.toml` (AIF001, AIF004, AIF010 e `unsafe_code`). O projeto não precisa de `clippy.toml` nem de `#![deny]` próprios.

- `forbidden_modules` (novo) barra módulos inteiros, como `std::fs`; as listas `forbidden_types`, `forbidden_methods` e `forbidden_macros` pegam itens avulsos.
- `composition_roots` lista caminhos de arquivos, como `cli/src/main.rs`.
- Itens `#[cfg(test)]` e `#[test]` não contam.

Limites conhecidos:

- A análise com `syn` segue `use` e apelidos do próprio arquivo, mas não vê imports com `*`, reexportações nem o conteúdo de macros.
- Um `#[allow(...)]` no código desliga as regras que vêm do clippy.
- AIF002 cobre funções públicas livres, não métodos (a macro ainda não aceita métodos).

## 8. Fuzzing (estágio `fuzz`)

- Roda depois do clippy e antes dos testes; o estágio `tests` pula os testes gerados. `aif fuzz` confere os tipos e roda só o fuzzing.
- CON001: a pós-condição da própria função falhou. CON002: a função entrou em pânico. CON003: não há gerador para um parâmetro (erro de compilação convertido). CON004: `requires` rejeitou quase tudo. CON005: o executor falhou.
- A semente é fixa (o mesmo código dá o mesmo resultado) e o número de casos vem de `fuzz_examples`.
- Parâmetros por referência (`&T`, `&str`, `&[T]`) são gerados como valores próprios.
- O cache é **por crate**, não por módulo, em `.aif/cache/fuzz.json`. A chave cobre a crate, as crates do projeto de que ela depende, os manifestos, o `Cargo.lock`, `fuzz_examples` e a versão do `aif`. Falha nunca é guardada. `aif fuzz --report` ignora o cache.

Limites conhecidos:

- Os limites de `requires` não estreitam a geração (o AIF em Python faz isso): intervalos estreitos terminam em CON004 e pedem `strategy(...)`.
- A amostragem pode não achar um caso raro; um estouro em `u8::MAX` passou com 100 casos.
- Mudanças na macro sem mudar a versão do `aif` não invalidam o cache.
- Contratos em métodos continuam sem suporte.

## 9. Fluxo do agente

- `aif check` ganhou dois estágios no começo: `agents` (AGT001) e `intents` (INT001-INT003). O índice é regravado no estágio `lint`.
- `.aif/index.json`: módulo -> símbolo (funções com assinatura e contrato, tipos com membros e métodos, traits).
- `aif hooks` instala `pre-commit` (`aif check`) e `commit-msg` (INT004-INT006) e não sobrescreve hooks que não sejam dele. Os hooks usam `aif` do `PATH` ou `AIF_BIN`.
- INT006 também dispensa `.cursor/`, gerado por `aif agents` (diferença em relação ao Python).
- `aif agents` cria um `.aif/protocol.md` padrão quando não existe.
- `aif patch` troca uma função, um tipo ou `Tipo.método` e confere se compila e se passa nas regras AIF; se não, desfaz. Não roda testes nem `fmt`, e não alcança itens dentro de módulos inline.

## 10. Acabamento

- O crate `aif` não está publicado: `aif init` grava no projeto o caminho do clone de onde o binário foi compilado (ou `--aif-path`). Publicar no crates.io ou usar dependência por git fica em aberto.
- `aif check --changed` estreita `format`, `lint` e `style`; os demais estágios cobrem tudo.
- Não há estágios em paralelo como no Python: o cargo trava o diretório de compilação.
- A detecção de um `--background` que morreu depende de `/proc` (Linux).
- README, `docs/` e CHANGELOG em inglês, como no AIF em Python; este registro e o `TASKS.md` em português.
- O CI (`.github/workflows/ci.yml`) roda a cada push e pull request no GitHub (`robmlopes/aif-rust`); a primeira execução passou.
