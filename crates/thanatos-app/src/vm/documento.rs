//! O documento aberto como a página Thanatos do painel o desenha (`kit/panel/ui/pages/thanatos.tsx`): cabeçalho com a
//! linha de estado, o `.md` sem as seções que a página desenha e a linha do tempo em horário local, com o início da
//! contagem, o vão até a correção e o evento que corrigiu.

use chrono::{DateTime, TimeZone};
use hades_ui::Tone;
use thanatos_core::jsdate::parse;
use thanatos_core::model::{Basis, Postmortem, TimelineSource};

/// `dur` do painel (`kit/panel/ui/app.tsx:94`), em segundos: `42 s`, `41 min`, `1,5 h`, `3 d`.
pub fn dur(s: f64) -> String {
    let arredonda = |x: f64| (x + 0.5).floor();
    if s < 60.0 {
        format!("{} s", arredonda(s))
    } else if s < 3600.0 {
        format!("{} min", arredonda(s / 60.0))
    } else if s < 86400.0 {
        // `toFixed(1)` arredonda o empate para cima, como `round` sobre o décimo
        let horas = format!("{:.1}", (s / 3600.0 * 10.0).round() / 10.0);
        format!("{} h", horas.replacen(".0", "", 1).replacen('.', ",", 1))
    } else {
        format!("{} d", arredonda(s / 86400.0))
    }
}

/// `ago` do painel (`kit/panel/ui/app.tsx:1223`): `agora` abaixo de 45 s, senão `há <dur>`; data ilegível dá `—`.
pub fn ago(iso: &str, agora_ms: i64) -> String {
    let Some(t) = parse(iso) else {
        return "—".to_owned();
    };
    let s = (agora_ms - t) as f64 / 1000.0;
    if s < 45.0 {
        "agora".to_owned()
    } else {
        format!("há {}", dur(s))
    }
}

/// `corrigido em 41 min`, a partir dos milissegundos do `timeToFix`.
pub fn corrigido_em(ms: f64) -> String {
    format!("corrigido em {}", dur(ms / 1000.0))
}

fn local<Tz: TimeZone>(ms: i64, tz: &Tz) -> Option<DateTime<Tz>> {
    tz.timestamp_millis_opt(ms).single()
}

/// `21/11, 13:02` no fuso `tz` (o `toLocaleString('pt-BR')` do painel com dia, mês, hora e minuto).
pub fn quando<Tz: TimeZone>(ms: i64, tz: &Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    local(ms, tz).map_or_else(String::new, |d| d.format("%d/%m, %H:%M").to_string())
}

/// `13:02` no fuso `tz`.
pub fn hora_local<Tz: TimeZone>(ms: i64, tz: &Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    local(ms, tz).map_or_else(String::new, |d| d.format("%H:%M").to_string())
}

/// Uma parte da linha de estado; `aviso` sai na cor de aviso.
#[derive(Clone, Debug, PartialEq)]
pub struct Parte {
    pub texto: String,
    pub aviso: bool,
}

/// Cabeçalho do documento (`Documento`, `thanatos.tsx:110`): título, a linha de estado e o resumo.
#[derive(Clone, Debug, PartialEq)]
pub struct Cabecalho {
    pub titulo: String,
    pub principal: String,
    pub resto: Vec<Parte>,
    pub resumo: String,
}

fn contagem(n: usize, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n > 1 { plural } else { singular })
}

pub fn cabecalho(pm: &Postmortem, agora_ms: i64) -> Cabecalho {
    let principal = pm.fix_data.time_to_fix.as_ref().map_or_else(
        || "sem correção mergeada".to_owned(),
        |t| corrigido_em(t.ms),
    );
    let mut resto = Vec::new();
    let mut parte = |texto: String, aviso: bool| resto.push(Parte { texto, aviso });
    let prs = pm.fix_data.prs.len();
    if prs > 0 {
        parte(contagem(prs, "PR", "PRs"), false);
    }
    let commits = pm.fix_data.commits.len();
    if commits > 0 {
        parte(contagem(commits, "commit", "commits"), false);
    }
    let lacunas = pm.gaps.len();
    if lacunas > 0 {
        parte(
            format!(
                "{} sem dado das PRs: edite o .md",
                contagem(lacunas, "seção", "seções")
            ),
            true,
        );
    }
    parte(format!("gerado {}", ago(&pm.created_at, agora_ms)), false);
    Cabecalho {
        titulo: pm.title.clone(),
        principal,
        resto,
        resumo: pm.summary.clone(),
    }
}

/// `semSecoes` (`thanatos.tsx:34`): o `.md` sem o título, o resumo e a linha do tempo, que a página desenha, e sem a
/// linha "Gerado em".
pub fn sem_secoes(md: &str) -> String {
    let mut saida: Vec<&str> = Vec::new();
    let mut pula = false;
    for l in md.split('\n') {
        if l.starts_with("# ") {
            continue;
        }
        if l.starts_with("## ") {
            pula = l.starts_with("## Resumo") || l.starts_with("## Linha do tempo");
        }
        if !pula {
            saida.push(l);
        }
    }
    let junto = saida.join("\n");
    let sem_espaco = junto.trim_start();
    let fim_da_linha = sem_espaco
        .strip_prefix("Gerado em ")
        .and_then(|resto| resto.find('\n').map(|i| &resto[i + 1..]));
    fim_da_linha.map_or_else(|| junto.clone(), str::to_owned)
}

/// Rótulo da origem do evento (`SRC`, `thanatos.tsx:52`).
pub fn rotulo_da_origem(fonte: TimelineSource) -> &'static str {
    match fonte {
        TimelineSource::Git => "git",
        TimelineSource::Gh => "GitHub",
        TimelineSource::Diario => "diário",
        TimelineSource::Fonte => "fonte externa",
    }
}

/// A cor identifica a origem do evento, não o estado.
pub fn tom_da_origem(fonte: TimelineSource) -> Tone {
    match fonte {
        TimelineSource::Git => Tone::Info,
        TimelineSource::Gh => Tone::Vivo,
        TimelineSource::Diario => Tone::Neutral,
        TimelineSource::Fonte => Tone::Warn,
    }
}

/// De onde a contagem do tempo até a correção partiu (`BASIS`, `thanatos.tsx:53`).
pub fn rotulo_da_base(base: Basis) -> &'static str {
    match base {
        Basis::Fonte => "início do incidente, segundo a fonte externa",
        Basis::Intervalo => "início do intervalo pedido",
        Basis::PrimeiroCommit => "primeiro commit da correção",
        Basis::AberturaDaPr => "abertura da PR de correção",
    }
}

/// Trecho do fio: inteiro antes do início da contagem, tracejado do início até a correção, medido depois dela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trecho {
    Antes,
    Vao,
    Depois,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marca {
    Evento,
    /// Início da contagem do tempo até a correção.
    Corte,
    /// O primeiro evento no fim da contagem: a correção.
    Correcao,
}

/// Uma linha da linha do tempo já marcada.
#[derive(Clone, Debug, PartialEq)]
pub struct LinhaMarcada {
    /// Data e hora na primeira linha de cada dia, só a hora nas outras.
    pub quando: String,
    pub marca: Marca,
    pub texto: String,
    /// Origem e tom do selo; o corte não tem.
    pub origem: Option<(&'static str, Tone)>,
    /// `corrigido em X` ao lado do evento da correção.
    pub corrigido_em: Option<String>,
    /// Fio acima e abaixo da marca; `None` na ponta.
    pub acima: Option<Trecho>,
    pub abaixo: Option<Trecho>,
}

struct Bruta {
    t: Option<i64>,
    marca: Marca,
    texto: String,
    origem: Option<TimelineSource>,
}

/// `LinhaDoTempo` (`thanatos.tsx:59`): eventos na ordem gravada, o corte antes do primeiro evento no início da contagem
/// (ou no fim) e a correção no primeiro evento a partir do fim. Data ilegível conta como depois da correção, como o
/// `NaN` nas comparações do JS.
pub fn linhas_marcadas<Tz: TimeZone>(pm: &Postmortem, tz: &Tz) -> Vec<LinhaMarcada>
where
    Tz::Offset: std::fmt::Display,
{
    let ttf = pm.fix_data.time_to_fix.as_ref();
    let (de, ate) = match ttf {
        Some(t) => (parse(&t.from), parse(&t.to)),
        None => (None, None),
    };
    let mut linhas: Vec<Bruta> = pm
        .timeline
        .iter()
        .map(|e| Bruta {
            t: parse(&e.ts),
            marca: Marca::Evento,
            texto: e.text.clone(),
            origem: Some(e.source),
        })
        .collect();
    if let Some(t) = ttf {
        let maior_igual =
            |x: Option<i64>, y: Option<i64>| matches!((x, y), (Some(x), Some(y)) if x >= y);
        let em = linhas
            .iter()
            .position(|r| maior_igual(r.t, de))
            .unwrap_or(linhas.len());
        linhas.insert(
            em,
            Bruta {
                t: de,
                marca: Marca::Corte,
                texto: rotulo_da_base(t.basis).to_owned(),
                origem: None,
            },
        );
        if let Some(r) = linhas
            .iter_mut()
            .find(|r| r.marca == Marca::Evento && maior_igual(r.t, ate))
        {
            r.marca = Marca::Correcao;
        }
    }
    let fase = |t: Option<i64>| match (ttf, de, ate, t) {
        (None, ..) => Trecho::Antes,
        (_, Some(de), _, Some(t)) if t < de => Trecho::Antes,
        (_, _, Some(ate), Some(t)) if t < ate => Trecho::Vao,
        _ => Trecho::Depois,
    };
    let n = linhas.len();
    let mut dia_anterior = None;
    linhas
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let dia = r.t.and_then(|t| local(t, tz)).map(|d| d.date_naive());
            let novo_dia = i == 0 || dia != dia_anterior;
            dia_anterior = dia;
            let quando_ = match r.t {
                Some(t) if novo_dia => quando(t, tz),
                Some(t) => hora_local(t, tz),
                None => String::new(),
            };
            let acima = if r.marca == Marca::Correcao {
                Trecho::Vao
            } else {
                fase(r.t)
            };
            let abaixo = if r.marca == Marca::Corte {
                Trecho::Vao
            } else {
                fase(r.t)
            };
            LinhaMarcada {
                quando: quando_,
                marca: r.marca,
                texto: if r.marca == Marca::Corte {
                    format!("Início da contagem: {}", r.texto)
                } else {
                    r.texto.clone()
                },
                origem: r.origem.map(|o| (rotulo_da_origem(o), tom_da_origem(o))),
                corrigido_em: match (r.marca, ttf) {
                    (Marca::Correcao, Some(t)) => Some(corrigido_em(t.ms)),
                    _ => None,
                },
                acima: (i > 0).then_some(acima),
                abaixo: (i + 1 < n).then_some(abaixo),
            }
        })
        .collect()
}
