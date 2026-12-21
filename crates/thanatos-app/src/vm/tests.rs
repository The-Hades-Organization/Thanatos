use thanatos_core::model::{
    Basis, CommitFact, FixData, Input, Postmortem, SourceMetric, SourceStatus, SourceSummary,
    TimeToFix, TimelineEntry, TimelineSource,
};

use super::*;

fn entrada(id: &str, criado: &str, lacunas: usize) -> IndexEntry {
    IndexEntry {
        id: id.to_owned(),
        title: "t".to_owned(),
        created_at: criado.to_owned(),
        kind: "pr".to_owned(),
        prs: vec![],
        files: 0,
        gaps: lacunas,
        time_to_fix_ms: None,
    }
}

fn documento() -> Postmortem {
    Postmortem {
        v: 1.0,
        id: "pr-1234".to_owned(),
        input: Input::Pr { number: 1234.0 },
        created_at: "2026-11-21T14:00:00.000Z".to_owned(),
        title: "fila travava o pronto".to_owned(),
        summary: String::new(),
        impact: String::new(),
        timeline: vec![
            TimelineEntry {
                ts: "2026-11-21T13:02:10.000Z".to_owned(),
                source: TimelineSource::Git,
                text: "commit".to_owned(),
            },
            TimelineEntry {
                ts: "2026-11-21T13:09:00.000Z".to_owned(),
                source: TimelineSource::Diario,
                text: "ready vermelho".to_owned(),
            },
            TimelineEntry {
                ts: "2026-11-21T13:10:00.000Z".to_owned(),
                source: TimelineSource::Diario,
                text: "outro".to_owned(),
            },
        ],
        cause: String::new(),
        fix: String::new(),
        fix_data: FixData {
            prs: vec![],
            commits: vec![CommitFact {
                sha: "a".to_owned(),
                subject: "s".to_owned(),
                author: "x".to_owned(),
                ts: "2026-11-21T13:02:10.000Z".to_owned(),
            }],
            files: vec![],
            authors: vec![],
            time_to_fix: Some(TimeToFix {
                ms: 41.0 * 60_000.0,
                from: "a".to_owned(),
                to: "b".to_owned(),
                basis: Basis::Fonte,
            }),
        },
        source: SourceSummary {
            status: SourceStatus::NoToken,
            note: "sem token do plugin".to_owned(),
            metrics: vec![SourceMetric {
                name: "pods".to_owned(),
                value: 2.0,
                unit: Some("un".to_owned()),
                ts: None,
            }],
        },
        gaps: vec![],
        extra: Default::default(),
    }
}

#[test]
fn tela_por_rotulo_e_por_tecla() {
    assert_eq!(Tela::de_rotulo("Fontes"), Some(Tela::Fontes));
    assert_eq!(Tela::de_rotulo("Novo"), Some(Tela::Novo));
    assert_eq!(Tela::de_rotulo("nada"), None);
    assert_eq!(tela_da_tecla("1"), Some(Tela::Postmortems));
    assert_eq!(tela_da_tecla("2"), Some(Tela::Novo));
    assert_eq!(tela_da_tecla("3"), Some(Tela::Fontes));
    assert_eq!(tela_da_tecla("4"), Some(Tela::Configuracoes));
    assert_eq!(tela_da_tecla("5"), Some(Tela::Busca));
    assert_eq!(tela_da_tecla("6"), Some(Tela::Citados));
    assert_eq!(tela_da_tecla("x"), None);
}

#[test]
fn tarefa_so_tem_uma_em_voo() {
    let mut t = Tarefa::default();
    let g = t.iniciar().expect("primeira");
    assert!(t.carregando());
    assert_eq!(t.iniciar(), None);
    assert!(t.concluir(g));
    assert!(!t.carregando());
    assert!(t.iniciar().is_some());
}

#[test]
fn tarefa_descarta_resultado_velho() {
    let mut t = Tarefa::default();
    let velha = t.iniciar().expect("primeira");
    t.invalidar();
    assert!(!t.carregando());
    let nova = t.iniciar().expect("segunda");
    assert!(!t.concluir(velha));
    assert!(
        t.carregando(),
        "o resultado velho não libera a execução nova"
    );
    assert!(t.concluir(nova));
}

#[test]
fn selecao_sobrevive_a_recarga_ou_cai_no_primeiro() {
    let lista = vec![entrada("a", "x", 0), entrada("b", "x", 0)];
    assert_eq!(selecao_valida(&lista, Some("b")), Some("b".to_owned()));
    assert_eq!(selecao_valida(&lista, Some("sumiu")), Some("a".to_owned()));
    assert_eq!(selecao_valida(&lista, None), Some("a".to_owned()));
    assert_eq!(selecao_valida(&[], Some("a")), None);
    assert_eq!(indice_do_id(&lista, Some("b")), Some(1));
    assert_eq!(indice_do_id(&lista, None), None);
}

#[test]
fn tempo_ate_a_correcao_no_formato_do_md() {
    let mut pm = documento();
    assert_eq!(tempo_ate_a_correcao(&pm), "41min");
    pm.fix_data.time_to_fix = None;
    assert_eq!(tempo_ate_a_correcao(&pm), "—");
}

#[test]
fn cartoes_das_quatro_fontes() {
    let c = cartoes_das_fontes(&documento());
    let nomes: Vec<_> = c.iter().map(|c| c.nome).collect();
    assert_eq!(nomes, ["git", "gh", "diário", "plugin"]);
    assert_eq!(c[0].resumo, "1 commit");
    assert_eq!((c[0].selo, c[0].tom), ("ok", Tone::Ok));
    assert_eq!(c[1].resumo, "0 PRs");
    assert_eq!((c[1].selo, c[1].tom), ("ausente", Tone::Neutral));
    assert_eq!(c[2].resumo, "2 eventos");
    assert_eq!(c[3].resumo, "1 métrica");
    assert_eq!((c[3].selo, c[3].tom), ("sem token", Tone::Warn));
    assert_eq!(c[3].nota.as_deref(), Some("sem token do plugin"));
}

#[test]
fn plugin_sem_metricas_e_sem_nota() {
    let mut pm = documento();
    pm.source.metrics.clear();
    pm.source.note.clear();
    pm.source.status = SourceStatus::Error;
    let c = cartoes_das_fontes(&pm);
    assert_eq!(c[3].resumo, "sem métricas");
    assert_eq!((c[3].selo, c[3].tom), ("erro", Tone::Bad));
    assert_eq!(c[3].nota, None);
}

#[test]
fn metricas_com_e_sem_unidade() {
    let mut pm = documento();
    pm.source.metrics.push(SourceMetric {
        name: "erros".to_owned(),
        value: 1.5,
        unit: None,
        ts: None,
    });
    assert_eq!(linhas_das_metricas(&pm), ["pods: 2 un", "erros: 1.5"]);
}

#[test]
fn rodape_com_plural() {
    assert_eq!(rodape_da_lista(1), "1 post-mortem");
    assert_eq!(rodape_da_lista(3), "3 post-mortems");
}

#[test]
fn info_nao_tem_id_repetido() {
    assert!(INFO.ids_repetidos().is_empty());
}

#[test]
fn toda_tela_do_trilho_tem_tela_info() {
    for t in Tela::TODAS {
        let info = INFO.tela(t.id()).expect("tela sem TelaInfo");
        assert_eq!((info.rotulo, info.icone), (t.rotulo(), t.icone()));
        assert_eq!(Tela::de_nome(info.id), Some(t));
    }
    assert_eq!(INFO.telas.len(), Tela::TODAS.len());
}

#[test]
fn integrado_tira_configuracoes() {
    let integrado = Embutida { integrado: true };
    assert!(telas(integrado).iter().all(|t| t.id != "configuracoes"));
    assert_eq!(telas(integrado).len(), TELAS.len() - 1);
    assert_eq!(telas(Embutida::default()), TELAS);
    assert_eq!(
        tela_embutida(Some("configuracoes"), integrado),
        Tela::Postmortems
    );
    assert_eq!(
        tela_embutida(Some("configuracoes"), Embutida::default()),
        Tela::Configuracoes
    );
    assert_eq!(tela_embutida(Some("fontes"), integrado), Tela::Fontes);
    assert_eq!(tela_embutida(Some("nada"), integrado), Tela::Postmortems);
    assert_eq!(tela_embutida(None, integrado), Tela::Postmortems);
}

mod documento_e_consulta {
    use chrono::FixedOffset;
    use hades_ui::Tone;
    use thanatos_core::cited::Touched;
    use thanatos_core::model::{
        Basis, Citation, FixPr, IndexEntry, SearchHit, TimeToFix, TimelineEntry, TimelineSource,
    };

    use super::{documento, entrada};
    use crate::vm::consulta::*;
    use crate::vm::documento::*;

    /// UTC-3, sem horário de verão.
    fn brt() -> FixedOffset {
        FixedOffset::west_opt(3 * 3600).unwrap()
    }

    const AGORA: i64 = 1_795_269_600_000; // 2026-11-21T14:00:00Z

    #[test]
    fn dur_como_o_painel() {
        assert_eq!(dur(42.4), "42 s");
        assert_eq!(dur(59.5), "60 s");
        assert_eq!(dur(41.0 * 60.0), "41 min");
        assert_eq!(dur(3600.0), "1 h");
        assert_eq!(dur(4500.0), "1,3 h");
        assert_eq!(dur(5400.0), "1,5 h");
        assert_eq!(dur(10.0 * 3600.0), "10 h");
        assert_eq!(dur(3.0 * 86400.0), "3 d");
    }

    #[test]
    fn ago_como_o_painel() {
        assert_eq!(ago("2026-11-21T13:59:30.000Z", AGORA), "agora");
        assert_eq!(ago("2026-11-21T13:30:00.000Z", AGORA), "há 30 min");
        assert_eq!(ago("2026-11-21T11:00:00.000Z", AGORA), "há 3 h");
        assert_eq!(ago("lixo", AGORA), "—");
    }

    #[test]
    fn horario_local() {
        let ms = thanatos_core::jsdate::parse("2026-11-21T13:02:44.000Z").unwrap();
        assert_eq!(quando(ms, &brt()), "21/11, 10:02");
        assert_eq!(hora_local(ms, &brt()), "10:02");
    }

    #[test]
    fn filtro_por_id_ou_titulo_sem_caixa() {
        let mut a = entrada("pr-1", "x", 0);
        a.title = "Fila travava".into();
        let mut b = entrada("card-FIX-7", "x", 0);
        b.title = "gateway".into();
        let lista = vec![a, b];
        assert_eq!(filtrar(&lista, ""), [0, 1]);
        assert_eq!(filtrar(&lista, "FILA"), [0]);
        assert_eq!(filtrar(&lista, "fix-7"), [1]);
        assert!(filtrar(&lista, "nada").is_empty());
        assert_eq!(resumo_da_lista(1, 2, "fila"), "1 de 2");
        assert_eq!(resumo_da_lista(2, 2, ""), "2");
        assert_eq!(vazio_do_filtro("x"), "Nada com \"x\".");
    }

    #[test]
    fn colunas_da_lista_com_titulo_e_correcao() {
        let mut e: IndexEntry = entrada("pr-1", "2026-11-21T11:00:00.000Z", 2);
        e.title = "fila".into();
        assert_eq!(
            celulas_lista(&e, AGORA),
            ["fila", "pr-1", "sem correção", "2", "há 3 h"]
        );
        e.time_to_fix_ms = Some(41.0 * 60_000.0);
        assert_eq!(celulas_lista(&e, AGORA)[2], "corrigido em 41 min");
    }

    #[test]
    fn cabecalho_com_prs_commits_e_lacunas() {
        let mut pm = documento();
        let c = cabecalho(&pm, AGORA);
        assert_eq!(c.titulo, "fila travava o pronto");
        assert_eq!(c.principal, "corrigido em 41 min");
        let textos: Vec<_> = c.resto.iter().map(|p| p.texto.as_str()).collect();
        assert_eq!(textos, ["1 commit", "gerado agora"]);
        pm.fix_data.time_to_fix = None;
        pm.fix_data.prs = vec![
            FixPr {
                number: 1,
                title: "t".into(),
                author: "a".into(),
                url: "u".into(),
                branch: "b".into(),
                merged_at: None,
            };
            2
        ];
        pm.gaps = vec!["causa".into(), "correção".into()];
        let c = cabecalho(&pm, AGORA);
        assert_eq!(c.principal, "sem correção mergeada");
        assert_eq!(c.resto[0].texto, "2 PRs");
        assert_eq!(
            c.resto[2],
            Parte {
                texto: "2 seções sem dado das PRs: edite o .md".into(),
                aviso: true
            }
        );
        pm.gaps.truncate(1);
        assert_eq!(
            cabecalho(&pm, AGORA).resto[2].texto,
            "1 seção sem dado das PRs: edite o .md"
        );
    }

    #[test]
    fn markdown_sem_titulo_resumo_linha_do_tempo_e_gerado_em() {
        let md = "# Post-mortem pr-1: T\n\nGerado em 2026 (UTC) por x.\n\n## Resumo\nx\n\n## Impacto\ni\n\n## Linha do tempo (UTC)\n- a\n\n## Causa\ny";
        assert_eq!(sem_secoes(md), "\n## Impacto\ni\n\n## Causa\ny");
        assert_eq!(sem_secoes("## Causa\ny"), "## Causa\ny");
    }

    fn evento(ts: &str, texto: &str) -> TimelineEntry {
        TimelineEntry {
            ts: ts.into(),
            source: TimelineSource::Gh,
            text: texto.into(),
        }
    }

    #[test]
    fn linha_do_tempo_com_corte_vao_e_correcao() {
        let mut pm = documento();
        pm.timeline = vec![
            evento("2026-11-21T12:00:00.000Z", "alerta"),
            evento("2026-11-21T13:00:00.000Z", "PR aberta"),
            evento("2026-11-21T13:41:00.000Z", "PR mergeada"),
            evento("2026-11-21T14:00:00.000Z", "deploy"),
        ];
        pm.fix_data.time_to_fix = Some(TimeToFix {
            ms: 41.0 * 60_000.0,
            from: "2026-11-21T13:00:00.000Z".into(),
            to: "2026-11-21T13:41:00.000Z".into(),
            basis: Basis::AberturaDaPr,
        });
        let l = linhas_marcadas(&pm, &brt());
        let marcas: Vec<_> = l.iter().map(|l| l.marca).collect();
        assert_eq!(
            marcas,
            [
                Marca::Evento,
                Marca::Corte,
                Marca::Evento,
                Marca::Correcao,
                Marca::Evento
            ]
        );
        assert_eq!(l[0].quando, "21/11, 09:00");
        assert_eq!(l[1].quando, "10:00");
        assert_eq!(l[1].texto, "Início da contagem: abertura da PR de correção");
        assert_eq!(l[1].origem, None);
        assert_eq!(l[2].origem, Some(("GitHub", Tone::Vivo)));
        assert_eq!(l[3].corrigido_em.as_deref(), Some("corrigido em 41 min"));
        let fios: Vec<_> = l.iter().map(|l| (l.acima, l.abaixo)).collect();
        assert_eq!(
            fios,
            [
                (None, Some(Trecho::Antes)),
                (Some(Trecho::Vao), Some(Trecho::Vao)),
                (Some(Trecho::Vao), Some(Trecho::Vao)),
                (Some(Trecho::Vao), Some(Trecho::Depois)),
                (Some(Trecho::Depois), None),
            ]
        );
    }

    #[test]
    fn linha_do_tempo_sem_correcao_e_corte_no_fim() {
        let mut pm = documento();
        pm.fix_data.time_to_fix = None;
        let l = linhas_marcadas(&pm, &brt());
        assert!(l.iter().all(|l| l.marca == Marca::Evento));
        assert!(
            l.iter()
                .flat_map(|l| [l.acima, l.abaixo])
                .flatten()
                .all(|t| t == Trecho::Antes)
        );
        pm.fix_data.time_to_fix = Some(TimeToFix {
            ms: 1.0,
            from: "2027-01-01T00:00:00Z".into(),
            to: "2027-01-02T00:00:00Z".into(),
            basis: Basis::Fonte,
        });
        let l = linhas_marcadas(&pm, &brt());
        assert_eq!(l.last().map(|l| l.marca), Some(Marca::Corte));
        assert_eq!(l.last().unwrap().quando, "31/12, 21:00");
        assert!(l.iter().all(|l| l.marca != Marca::Correcao));
    }

    #[test]
    fn busca_valida_o_termo() {
        assert_eq!(termo_valido("  "), None);
        assert_eq!(termo_valido(" fila "), Some("fila".into()));
        let h = SearchHit {
            id: "pr-1".into(),
            title: "t".into(),
            line: "linha".into(),
        };
        assert_eq!(celulas_busca(&h), ["pr-1", "t", "linha"]);
        assert_eq!(resumo_da_busca(2, "x"), "2 post-mortems com \"x\".");
        assert_eq!(resumo_da_busca(0, "x"), "Nenhum post-mortem com \"x\".");
    }

    #[test]
    fn alvo_dos_citados_por_modo() {
        assert_eq!(
            alvo_citados(ModoCitados::Base, " origin/main "),
            Ok(Touched::Base("origin/main".into()))
        );
        assert!(alvo_citados(ModoCitados::Base, "").is_err());
        assert_eq!(
            alvo_citados(ModoCitados::Pr, "12"),
            Ok(Touched::Pr("12".into()))
        );
        assert!(alvo_citados(ModoCitados::Pr, "#12").is_err());
        assert_eq!(
            alvo_citados(ModoCitados::Arquivos, "a.ts\n b.ts"),
            Ok(Touched::Files(vec!["a.ts".into(), "b.ts".into()]))
        );
        assert!(alvo_citados(ModoCitados::Arquivos, " ").is_err());
        assert_eq!(
            ModoCitados::de_indice(ModoCitados::Pr.indice()),
            ModoCitados::Pr
        );
    }

    #[test]
    fn citacoes_em_horario_local() {
        let c = Citation {
            file: "src/a.ts".into(),
            id: "pr-1".into(),
            title: "t".into(),
            merged_at: Some("2026-11-21T13:00:00Z".into()),
        };
        assert_eq!(
            celulas_citados(&c, &brt()),
            ["src/a.ts", "pr-1", "t", "21/11, 10:00"]
        );
        assert_eq!(
            resumo_dos_citados(3, 0),
            "3 arquivos tocados; nenhum citado em post-mortem anterior."
        );
        assert_eq!(
            resumo_dos_citados(1, 1),
            "1 arquivo tocado; 1 já citado em post-mortem anterior: leia antes de mexer."
        );
    }
}
