# Thanatos

[English](README.md) · **Português (Brasil)**

Thanatos: ferramenta do Hades, reescrita em Rust.

## Crates

- `crates/thanatos-core`: regra de negócio, sem interface.
- `crates/thanatos-cli`: binário `thanatos` (clap).
- `crates/thanatos-app`: view gpui exportada e binário `thanatos-app`.

## Estado

- **CLI:** o binário `thanatos` cobre o `hades thanatos` (`new`, `list`, `show`, `search` e `cited`); a paridade com a
  versão em TypeScript roda no CI (`parity/cases.toml`).
- **App:** o `thanatos-app` tem as telas Post-mortems (lista com filtro por id ou título, documento com a linha de
  estado e a linha do tempo em horário local, com o início da contagem e a correção), Fontes, Busca, Citados, Novo e
  Configurações, e é embutível no painel do Hades (`FerramentaEmbutida`, Hades-UI v0.3.0).
- **Ligar no Hades:** com `HADES_THANATOS_IMPL=rust` (Configurações, grupo Orquestração), o `hades thanatos …` passa a
  chamar o binário `thanatos` do `HADES_THANATOS_BIN` ou do PATH; sem o binário o comando falha com código 69, sem
  voltar ao TS. O padrão `ts` segue usando a versão em TypeScript.

## Relação com o Hades-Skill

Faz parte da reescrita em Rust das ferramentas do [Hades-Skill](https://github.com/The-Hades-Organization/Hades-Skill). O Hades-Skill continua sendo a fonte até o corte, quando passa a chamar o binário.

## Licença

MIT. Veja `LICENSE`.
