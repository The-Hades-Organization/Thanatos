//! Arquivos tocados que o `cited` confere contra os post-mortems anteriores (`touchedFiles`,
//! `src/commands/thanatos.ts:159`). O CLI e a tela "Citados" do app usam a mesma regra.

use std::fmt;

use crate::gather::Exec;
use crate::jsstr::trim;

/// De onde vêm os arquivos tocados: `--base <ref>`, `--pr <n>` ou a lista dada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Touched {
    Base(String),
    Pr(String),
    Files(Vec<String>),
}

/// `Usage`: o pedido é inválido (o CLI sai com o código de uso); `Fail`: o `git` ou o `gh` falhou.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TouchedError {
    Usage(String),
    Fail(String),
}

impl fmt::Display for TouchedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TouchedError::Usage(m) | TouchedError::Fail(m) => f.write_str(m),
        }
    }
}

fn last_line(stderr: &str) -> &str {
    trim(stderr).rsplit('\n').next().unwrap_or("falhou")
}

fn lines(stdout: &str) -> Vec<String> {
    stdout
        .split('\n')
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `true` se `pr` é o número de uma PR (só dígitos), como o `/^\d+$/` do TS.
pub fn is_pr_number(pr: &str) -> bool {
    !pr.is_empty() && pr.bytes().all(|b| b.is_ascii_digit())
}

/// `touchedFiles` (`src/commands/thanatos.ts:159`): `git diff --name-only <base>...HEAD`, os arquivos da PR pelo `gh`
/// ou a lista como veio.
pub fn touched_files(
    exec: &dyn Exec,
    repo: &str,
    alvo: &Touched,
) -> Result<Vec<String>, TouchedError> {
    match alvo {
        Touched::Base(base) => {
            let range = format!("{base}...HEAD");
            let r = exec.run("git", &["diff", "--name-only", &range]);
            if r.status != 0 {
                return Err(TouchedError::Fail(format!(
                    "git diff {range}: {}",
                    last_line(&r.stderr)
                )));
            }
            Ok(lines(&r.stdout))
        }
        Touched::Pr(pr) => {
            if !is_pr_number(pr) {
                return Err(TouchedError::Usage(format!("--pr é o número da PR: {pr}")));
            }
            let args = [
                "pr",
                "view",
                pr,
                "-R",
                repo,
                "--json",
                "files",
                "--jq",
                ".files[].path",
            ];
            let r = exec.run("gh", &args);
            if r.status != 0 {
                return Err(TouchedError::Fail(format!(
                    "gh pr view {pr}: {}",
                    last_line(&r.stderr)
                )));
            }
            Ok(lines(&r.stdout))
        }
        Touched::Files(files) => Ok(files.clone()),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::gather::ProcResult;

    #[test]
    fn base_usa_o_diff_de_tres_pontos() {
        let chamadas = RefCell::new(Vec::new());
        let exec = |c: &str, a: &[&str]| {
            chamadas.borrow_mut().push(format!("{c} {}", a.join(" ")));
            ProcResult::ok("src/a.ts\n\nsrc/b.ts\n")
        };
        let r = touched_files(&exec, "a/b", &Touched::Base("origin/main".into())).unwrap();
        assert_eq!(r, ["src/a.ts", "src/b.ts"]);
        assert_eq!(
            chamadas.borrow().as_slice(),
            ["git diff --name-only origin/main...HEAD"]
        );
    }

    #[test]
    fn pr_le_os_arquivos_pelo_gh() {
        let chamadas = RefCell::new(Vec::new());
        let exec = |c: &str, a: &[&str]| {
            chamadas.borrow_mut().push(format!("{c} {}", a.join(" ")));
            ProcResult::ok("src/x.ts\n")
        };
        let r = touched_files(&exec, "a/b", &Touched::Pr("12".into())).unwrap();
        assert_eq!(r, ["src/x.ts"]);
        assert_eq!(
            chamadas.borrow().as_slice(),
            ["gh pr view 12 -R a/b --json files --jq .files[].path"]
        );
    }

    #[test]
    fn pr_que_nao_e_numero_e_erro_de_uso() {
        let exec = |_: &str, _: &[&str]| -> ProcResult { unreachable!() };
        assert_eq!(
            touched_files(&exec, "a/b", &Touched::Pr("12a".into())),
            Err(TouchedError::Usage("--pr é o número da PR: 12a".into()))
        );
    }

    #[test]
    fn falha_traz_a_ultima_linha_do_stderr() {
        let exec = |_: &str, _: &[&str]| ProcResult::fail("aviso\nfatal: ref ruim\n");
        assert_eq!(
            touched_files(&exec, "a/b", &Touched::Base("x".into())),
            Err(TouchedError::Fail(
                "git diff x...HEAD: fatal: ref ruim".into()
            ))
        );
        assert_eq!(
            touched_files(&exec, "a/b", &Touched::Pr("3".into()))
                .unwrap_err()
                .to_string(),
            "gh pr view 3: fatal: ref ruim"
        );
    }

    #[test]
    fn lista_volta_como_veio() {
        let exec = |_: &str, _: &[&str]| -> ProcResult { unreachable!() };
        let files = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(
            touched_files(&exec, "a/b", &Touched::Files(files.clone())),
            Ok(files)
        );
    }
}
