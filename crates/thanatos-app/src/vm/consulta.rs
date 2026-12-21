//! Consultas sobre os post-mortems gravados: o filtro da lista (`thanatos.tsx:138`), a busca no texto
//! (`hades thanatos search`) e os arquivos já citados (`hades thanatos cited`).

use thanatos_core::cited::{Touched, is_pr_number};
use thanatos_core::jsdate::parse;
use thanatos_core::model::{Citation, IndexEntry, SearchHit};

use super::documento::{ago, corrigido_em, quando};

/// Índices da lista cujo `id título` contém `q`, sem caixa; `q` vazio mostra tudo.
pub fn filtrar(lista: &[IndexEntry], q: &str) -> Vec<usize> {
    let q = q.to_lowercase();
    lista
        .iter()
        .enumerate()
        .filter(|(_, e)| format!("{} {}", e.id, e.title).to_lowercase().contains(&q))
        .map(|(i, _)| i)
        .collect()
}

/// Contagem do cabeçalho da lista: `N de M` com filtro, `M` sem.
pub fn resumo_da_lista(mostrados: usize, total: usize, q: &str) -> String {
    if q.is_empty() {
        total.to_string()
    } else {
        format!("{mostrados} de {total}")
    }
}

/// Texto da tabela quando o filtro não acha nada.
pub fn vazio_do_filtro(q: &str) -> String {
    if q.is_empty() {
        "Nenhum post-mortem".to_owned()
    } else {
        format!("Nada com \"{q}\".")
    }
}

pub const COLUNAS_LISTA: [&str; 5] = ["Título", "Id", "Correção", "Lacunas", "Gerado"];

/// `corrigido em X` ou `sem correção`, como a linha da lista do painel.
pub fn correcao_da_lista(e: &IndexEntry) -> String {
    e.time_to_fix_ms
        .map_or_else(|| "sem correção".to_owned(), corrigido_em)
}

pub fn celulas_lista(e: &IndexEntry, agora_ms: i64) -> [String; 5] {
    [
        e.title.clone(),
        e.id.clone(),
        correcao_da_lista(e),
        e.gaps.to_string(),
        ago(&e.created_at, agora_ms),
    ]
}

pub const COLUNAS_BUSCA: [&str; 3] = ["Id", "Título", "Trecho"];

pub fn celulas_busca(h: &SearchHit) -> [String; 3] {
    [h.id.clone(), h.title.clone(), h.line.clone()]
}

/// `N post-mortem(s) com "termo"`.
pub fn resumo_da_busca(n: usize, termo: &str) -> String {
    match n {
        0 => format!("Nenhum post-mortem com \"{termo}\"."),
        1 => format!("1 post-mortem com \"{termo}\"."),
        _ => format!("{n} post-mortems com \"{termo}\"."),
    }
}

/// O termo da busca, ou `None` se vazio (o CLI recusa termo vazio).
pub fn termo_valido(texto: &str) -> Option<String> {
    let t = texto.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

/// De onde vêm os arquivos tocados na tela "Citados".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModoCitados {
    #[default]
    Base,
    Pr,
    Arquivos,
}

impl ModoCitados {
    pub const TODOS: [ModoCitados; 3] = [ModoCitados::Base, ModoCitados::Pr, ModoCitados::Arquivos];

    pub fn rotulo(self) -> &'static str {
        match self {
            ModoCitados::Base => "Branch atual",
            ModoCitados::Pr => "PR",
            ModoCitados::Arquivos => "Arquivos",
        }
    }

    pub fn dica(self) -> &'static str {
        match self {
            ModoCitados::Base => "ref base, ex.: origin/main (compara com HEAD)",
            ModoCitados::Pr => "número da PR, ex.: 123",
            ModoCitados::Arquivos => "caminhos do repo separados por espaço",
        }
    }

    pub fn indice(self) -> usize {
        Self::TODOS.iter().position(|m| *m == self).unwrap_or(0)
    }

    pub fn de_indice(i: usize) -> Self {
        Self::TODOS.get(i).copied().unwrap_or_default()
    }
}

/// O alvo do `cited` a partir do campo; erro curto quando não dá para conferir.
pub fn alvo_citados(modo: ModoCitados, texto: &str) -> Result<Touched, &'static str> {
    let t = texto.trim();
    match modo {
        ModoCitados::Base if t.is_empty() => Err("informe a ref base"),
        ModoCitados::Base => Ok(Touched::Base(t.to_owned())),
        ModoCitados::Pr if is_pr_number(t) => Ok(Touched::Pr(t.to_owned())),
        ModoCitados::Pr => Err("o número da PR, só dígitos"),
        ModoCitados::Arquivos => {
            let arquivos: Vec<String> = t.split_whitespace().map(str::to_owned).collect();
            if arquivos.is_empty() {
                Err("informe ao menos um arquivo")
            } else {
                Ok(Touched::Files(arquivos))
            }
        }
    }
}

pub const COLUNAS_CITADOS: [&str; 4] = ["Arquivo", "Post-mortem", "Título", "Correção em"];

pub fn celulas_citados<Tz: chrono::TimeZone>(c: &Citation, tz: &Tz) -> [String; 4]
where
    Tz::Offset: std::fmt::Display,
{
    let correcao = c
        .merged_at
        .as_deref()
        .and_then(parse)
        .map_or_else(|| "—".to_owned(), |ms| quando(ms, tz));
    [c.file.clone(), c.id.clone(), c.title.clone(), correcao]
}

/// `N arquivo(s) tocado(s); M citação(ões)` ou o aviso de que nada foi citado.
pub fn resumo_dos_citados(tocados: usize, citacoes: usize) -> String {
    let arquivos = if tocados == 1 {
        "1 arquivo tocado".to_owned()
    } else {
        format!("{tocados} arquivos tocados")
    };
    match citacoes {
        0 => format!("{arquivos}; nenhum citado em post-mortem anterior."),
        1 => format!("{arquivos}; 1 já citado em post-mortem anterior: leia antes de mexer."),
        n => format!("{arquivos}; {n} citações em post-mortems anteriores: leia antes de mexer."),
    }
}
