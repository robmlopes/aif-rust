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
