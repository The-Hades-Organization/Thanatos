# Thanatos

**English** · [Português (Brasil)](README.pt-BR.md)

Thanatos: a Hades tool, rewritten in Rust.

## Crates

- `crates/thanatos-core`: business rules, no interface.
- `crates/thanatos-cli`: the `thanatos` binary (clap).
- `crates/thanatos-app`: exported gpui view and the `thanatos-app` binary.

## Status

- **CLI:** the `thanatos` binary covers `hades thanatos` (`new`, `list`, `show`, `search` and `cited`). Parity with the
  TypeScript version runs in CI (`parity/cases.toml`).
- **App:** `thanatos-app` has the screens Post-mortems (a list with a filter by id or title, and the document with the
  status line and the timeline in local time, with the start of the count and the fix), Fontes (sources), Busca
  (search), Citados (cited), Novo (new) and Configurações (settings). It can be embedded in the Hades panel
  (`FerramentaEmbutida`, Hades-UI v0.3.0).
- **Enable it in Hades:** with `HADES_THANATOS_IMPL=rust` (Configurações, Orquestração group), `hades thanatos …` calls
  the `thanatos` binary from `HADES_THANATOS_BIN` or from PATH. Without the binary the command fails with code 69 and
  does not fall back to TS. The default `ts` keeps using the TypeScript version.

## Relationship with Hades-Skill

This is part of the Rust rewrite of the [Hades-Skill](https://github.com/The-Hades-Organization/Hades-Skill) tools. Hades-Skill remains the source until the cutover, when it starts calling the binary.

## License

MIT. See `LICENSE`.
