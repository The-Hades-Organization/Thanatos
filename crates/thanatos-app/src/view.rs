//! `ThanatosView`: casca (topo, rail, status) e as telas Post-mortems e Fontes.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, SharedString, StatefulInteractiveElement,
    Styled, Window, div, px, relative,
};
use gpui_component::input::{InputEvent, InputState};
use hades_core::Env;
use hades_ui::components::{
    Align, Button, Card, Confirm, CopyButton, DataTable, EmptyState, MarkdownView, MetaList, Meter,
    Page, PageHeader, Rail, RailBrand, RailGroup, RailItem, RailStat, Segmented, SettingOrigin,
    SettingRow, SettingsBar, SettingsGroup, Skeleton, Spinner, StatusBadge, StatusBar, TermBlock,
    TextField,
};
use hades_ui::embed::{Embutida, FerramentaEmbutida, FerramentaInfo};
use hades_ui::icons::IconName;
use hades_ui::tokens::space;
use hades_ui::{Tone, palette};

use crate::linha_do_tempo::LinhaDoTempo;
use crate::service::{self, Citados, ConfigDoCore, Contexto, Criado, Documento, FonteConfig};
use crate::vm::config::{Origem, Pagina, Tipo};
use crate::vm::consulta::{self, COLUNAS_BUSCA, COLUNAS_CITADOS, COLUNAS_LISTA, ModoCitados};
use crate::vm::documento;
use crate::vm::novo::{self, AVISO_REFAZER, Confirmacao, Modo, Validacao};
use crate::vm::{self, Tarefa, Tela};
use thanatos_core::model::{IndexEntry, SearchHit};

const PERIODO_MS: u64 = 1000;
const TIQUES_LISTA: u32 = 5;
const FRACAO_LISTA: f32 = 0.46;

pub struct ThanatosView {
    env: Env,
    cwd: PathBuf,
    tela: Tela,
    dir: Option<PathBuf>,
    lista: Vec<IndexEntry>,
    selecionado: Option<String>,
    documento: Option<Documento>,
    aviso: Option<String>,
    foco: FocusHandle,
    tique: u32,
    t_lista: Tarefa,
    t_documento: Tarefa,
    ctx: Option<Contexto>,
    campo: Entity<InputState>,
    modo: Modo,
    validacao: Validacao,
    resultado: Option<Result<Criado, String>>,
    confirmacao: Confirmacao,
    t_criar: Tarefa,
    t_editor: Tarefa,
    recolhida: bool,
    fonte_config: Arc<dyn FonteConfig>,
    config: Pagina,
    config_erro: Option<String>,
    config_salvo: bool,
    campos_config: Vec<Option<Entity<InputState>>>,
    t_config: Tarefa,
    t_gravar: Tarefa,
    opts: Embutida,
    filtro: Entity<InputState>,
    filtro_texto: String,
    campo_busca: Entity<InputState>,
    busca: Option<Result<(String, Vec<SearchHit>), String>>,
    t_busca: Tarefa,
    campo_citados: Entity<InputState>,
    modo_citados: ModoCitados,
    erro_citados: Option<&'static str>,
    citados: Option<Result<Citados, String>>,
    t_citados: Tarefa,
}

/// Agora, pelo relógio do Hades (`HADES_NOW` nos testes), ou o do sistema.
fn agora_ms(env: &Env) -> i64 {
    hades_core::clock::now_ms(env).unwrap_or_else(|_| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64)
    })
}

impl ThanatosView {
    pub fn new(
        env: Env,
        cwd: PathBuf,
        foco: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let campo = cx.new(|cx| InputState::new(window, cx).placeholder(Modo::default().dica()));
        cx.subscribe_in(&campo, window, |v, _, e: &InputEvent, _, cx| match e {
            InputEvent::Change => {
                v.revalidar(cx);
                cx.notify();
            }
            InputEvent::PressEnter { .. } => v.gerar(cx),
            _ => {}
        })
        .detach();
        let filtro =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filtrar por id ou título"));
        cx.subscribe_in(&filtro, window, |v, campo, e: &InputEvent, _, cx| {
            if matches!(e, InputEvent::Change) {
                v.filtro_texto = campo.read(cx).value().to_string();
                cx.notify();
            }
        })
        .detach();
        let campo_busca =
            cx.new(|cx| InputState::new(window, cx).placeholder("trecho do texto, ex.: timeout"));
        cx.subscribe_in(&campo_busca, window, |v, _, e: &InputEvent, _, cx| {
            if matches!(e, InputEvent::PressEnter { .. }) {
                v.buscar(cx);
            }
        })
        .detach();
        let campo_citados =
            cx.new(|cx| InputState::new(window, cx).placeholder(ModoCitados::default().dica()));
        cx.subscribe_in(
            &campo_citados,
            window,
            |v, _, e: &InputEvent, _, cx| match e {
                InputEvent::Change => {
                    v.erro_citados = None;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => v.conferir_citados(cx),
                _ => {}
            },
        )
        .detach();
        let mut view = Self {
            tela: Tela::Postmortems,
            dir: None,
            lista: Vec::new(),
            selecionado: None,
            documento: None,
            aviso: None,
            foco,
            tique: 0,
            t_lista: Tarefa::default(),
            t_documento: Tarefa::default(),
            ctx: None,
            campo,
            modo: Modo::default(),
            validacao: Validacao::Vazia,
            resultado: None,
            confirmacao: Confirmacao::default(),
            t_criar: Tarefa::default(),
            t_editor: Tarefa::default(),
            recolhida: false,
            fonte_config: Arc::new(ConfigDoCore::new(env.clone(), cwd.clone())),
            config: Pagina::default(),
            config_erro: None,
            config_salvo: false,
            campos_config: Vec::new(),
            t_config: Tarefa::default(),
            t_gravar: Tarefa::default(),
            opts: Embutida::default(),
            filtro,
            filtro_texto: String::new(),
            campo_busca,
            busca: None,
            t_busca: Tarefa::default(),
            campo_citados,
            modo_citados: ModoCitados::default(),
            erro_citados: None,
            citados: None,
            t_citados: Tarefa::default(),
            env,
            cwd,
        };
        view.recarregar(cx);
        view
    }

    /// Resolve a pasta e lista os post-mortems no executor de fundo; ao voltar, reabre o documento selecionado.
    fn recarregar(&mut self, cx: &mut Context<Self>) {
        let Some(g) = self.t_lista.iniciar() else {
            return;
        };
        let (env, cwd, ctx) = (self.env.clone(), self.cwd.clone(), self.ctx.clone());
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move {
                    let ctx = match ctx {
                        Some(c) => c,
                        None => service::contexto(&env, &cwd).map_err(|e| e.to_string())?,
                    };
                    let lista = service::listar(&ctx.dir);
                    Ok::<_, String>((ctx, lista))
                })
                .await;
            let _ = this.update(cx, |v, cx| {
                if !v.t_lista.concluir(g) {
                    return;
                }
                match r {
                    Ok((ctx, lista)) => {
                        v.dir = Some(ctx.dir.clone());
                        v.ctx = Some(ctx);
                        v.revalidar(cx);
                        let novo = vm::selecao_valida(&lista, v.selecionado.as_deref());
                        let mudou = novo != v.selecionado;
                        v.lista = lista;
                        v.selecionado = novo;
                        v.aviso = None;
                        if mudou || v.documento.is_none() {
                            v.abrir_selecionado(cx);
                        }
                    }
                    Err(e) => v.aviso = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Lê `.json` e `.md` do selecionado no executor de fundo; trocar de selecionado descarta a leitura em voo.
    fn abrir_selecionado(&mut self, cx: &mut Context<Self>) {
        self.t_documento.invalidar();
        let (Some(dir), Some(id)) = (self.dir.clone(), self.selecionado.clone()) else {
            self.documento = None;
            return;
        };
        let Some(g) = self.t_documento.iniciar() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move { service::abrir(&dir, &id).map_err(|e| e.to_string()) })
                .await;
            let _ = this.update(cx, |v, cx| {
                if !v.t_documento.concluir(g) {
                    return;
                }
                match r {
                    Ok(doc) => {
                        v.documento = doc;
                        v.aviso = None;
                    }
                    Err(e) => {
                        v.documento = None;
                        v.aviso = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn revalidar(&mut self, cx: &mut Context<Self>) {
        let texto = self.campo.read(cx).value();
        let padrao = self.ctx.as_ref().and_then(|c| c.card_pattern.as_deref());
        self.validacao = novo::validar(self.modo, &texto, padrao);
    }

    fn mudar_modo(&mut self, modo: Modo, window: &mut Window, cx: &mut Context<Self>) {
        self.modo = modo;
        self.campo
            .update(cx, |c, cx| c.set_placeholder(modo.dica(), window, cx));
        self.revalidar(cx);
        cx.notify();
    }

    /// Por que "Gerar" está desligado, ou `None` se pode gerar.
    fn motivo_sem_gerar(&self) -> Option<&'static str> {
        if self.ctx.is_none() {
            return Some("projeto ainda não carregado");
        }
        if self.t_criar.carregando() {
            return Some("gerando…");
        }
        let Some(id) = self.validacao.id() else {
            return Some("informe uma entrada válida");
        };
        self.lista
            .iter()
            .any(|e| e.id == id)
            .then_some("já existe: use Refazer em Post-mortems")
    }

    fn gerar(&mut self, cx: &mut Context<Self>) {
        if self.motivo_sem_gerar().is_some() {
            return;
        }
        let texto = self.campo.read(cx).value().to_string();
        self.criar(texto, false, cx);
    }

    /// Roda `criar` no executor de fundo; ao voltar, mostra o resultado e abre o documento gravado.
    fn criar(&mut self, texto: String, force: bool, cx: &mut Context<Self>) {
        let Some(ctx) = self.ctx.clone() else {
            return;
        };
        let Some(g) = self.t_criar.iniciar() else {
            return;
        };
        self.resultado = None;
        let env = self.env.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move { service::criar(&env, &ctx, &texto, force) })
                .await;
            let _ = this.update(cx, |v, cx| {
                if !v.t_criar.concluir(g) {
                    return;
                }
                if let Ok(c) = &r {
                    v.selecionado = Some(c.id.clone());
                    v.documento = None;
                    v.recarregar(cx);
                    v.abrir_selecionado(cx);
                }
                v.resultado = Some(r);
                cx.notify();
            });
        })
        .detach();
    }

    /// Refazer confirmado: regera a partir da entrada gravada no `.json`, com `force`.
    fn refazer(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.confirmacao.confirmar() else {
            return;
        };
        let texto = match &self.documento {
            Some(d) if d.postmortem.id == id => novo::entrada_do_documento(&d.postmortem.input),
            _ => return,
        };
        self.tela = Tela::Novo;
        self.criar(texto, true, cx);
    }

    /// Abre o `.md` no editor do sistema, fora da thread da interface.
    fn editar(&mut self, cx: &mut Context<Self>) {
        let Some(caminho) = self.documento.as_ref().map(|d| d.caminho_md.clone()) else {
            return;
        };
        let Some(g) = self.t_editor.iniciar() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move { service::abrir_no_editor(&caminho) })
                .await;
            let _ = this.update(cx, |v, cx| {
                if !v.t_editor.concluir(g) {
                    return;
                }
                if let Err(e) = r {
                    v.aviso = Some(e);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// `indice` é a posição na lista filtrada.
    fn selecionar(&mut self, indice: usize, cx: &mut Context<Self>) {
        let visiveis = consulta::filtrar(&self.lista, &self.filtro_texto);
        let Some(id) = visiveis
            .get(indice)
            .and_then(|i| self.lista.get(*i))
            .map(|e| e.id.clone())
        else {
            return;
        };
        self.abrir_id(id, cx);
    }

    fn abrir_id(&mut self, id: String, cx: &mut Context<Self>) {
        if self.selecionado.as_deref() == Some(id.as_str()) {
            return;
        }
        self.selecionado = Some(id);
        self.documento = None;
        self.abrir_selecionado(cx);
    }

    /// Abre em Post-mortems o documento de um resultado de Busca ou Citados.
    fn ir_para(&mut self, id: String, cx: &mut Context<Self>) {
        self.abrir_id(id, cx);
        self.mudar_tela(Tela::Postmortems, cx);
    }

    /// `thanatos search <termo>` no executor de fundo.
    fn buscar(&mut self, cx: &mut Context<Self>) {
        let Some(termo) = consulta::termo_valido(&self.campo_busca.read(cx).value()) else {
            return;
        };
        let Some(dir) = self.dir.clone() else {
            return;
        };
        self.t_busca.invalidar();
        let Some(g) = self.t_busca.iniciar() else {
            return;
        };
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move { service::buscar(&dir, &termo).map(|h| (termo, h)) })
                .await;
            let _ = this.update(cx, |v, cx| {
                if !v.t_busca.concluir(g) {
                    return;
                }
                v.busca = Some(r);
                cx.notify();
            });
        })
        .detach();
    }

    fn mudar_modo_citados(
        &mut self,
        modo: ModoCitados,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.modo_citados = modo;
        self.erro_citados = None;
        self.campo_citados
            .update(cx, |c, cx| c.set_placeholder(modo.dica(), window, cx));
        cx.notify();
    }

    /// `thanatos cited` no executor de fundo: `git diff`/`gh pr view` e a conferência nos post-mortems.
    fn conferir_citados(&mut self, cx: &mut Context<Self>) {
        let Some(ctx) = self.ctx.clone() else {
            return;
        };
        let texto = self.campo_citados.read(cx).value().to_string();
        let alvo = match consulta::alvo_citados(self.modo_citados, &texto) {
            Ok(a) => a,
            Err(e) => {
                self.erro_citados = Some(e);
                cx.notify();
                return;
            }
        };
        self.t_citados.invalidar();
        let Some(g) = self.t_citados.iniciar() else {
            return;
        };
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move { service::citados(&ctx, &alvo) })
                .await;
            let _ = this.update(cx, |v, cx| {
                if !v.t_citados.concluir(g) {
                    return;
                }
                v.citados = Some(r);
                cx.notify();
            });
        })
        .detach();
    }

    /// Algum campo de texto da tela tem o foco: as teclas são dele, não do atalho de tela.
    fn digitando(&self, window: &Window, cx: &App) -> bool {
        [&self.filtro, &self.campo_busca, &self.campo_citados]
            .iter()
            .any(|c| c.read(cx).focus_handle(cx).is_focused(window))
    }

    fn tiquetaque(&mut self, cx: &mut Context<Self>) {
        self.tique = self.tique.wrapping_add(1);
        if self.tique.is_multiple_of(TIQUES_LISTA) {
            self.recarregar(cx);
        }
    }

    pub fn iniciar(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(PERIODO_MS))
                    .await;
                if this.update(cx, |v, cx| v.tiquetaque(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn mudar_tela(&mut self, tela: Tela, cx: &mut Context<Self>) {
        self.tela = tela;
        self.recarregar(cx);
        if tela == Tela::Configuracoes && self.config.pendentes() == 0 {
            self.carregar_config(cx);
        }
    }

    /// Troca a origem da página Configurações (painel do Hades na F6); a leitura seguinte já vem dela.
    pub fn usar_fonte_de_config(&mut self, fonte: Arc<dyn FonteConfig>, cx: &mut Context<Self>) {
        self.fonte_config = fonte;
        self.config = Pagina::default();
        self.campos_config.clear();
        self.carregar_config(cx);
    }

    /// Lê as chaves `HADES_THANATOS_*` pela fonte, no executor de fundo.
    fn carregar_config(&mut self, cx: &mut Context<Self>) {
        let Some(g) = self.t_config.iniciar() else {
            return;
        };
        let fonte = self.fonte_config.clone();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move { fonte.ler() })
                .await;
            let _ = this.update(cx, |v, cx| {
                if !v.t_config.concluir(g) {
                    return;
                }
                match r {
                    Ok(chaves) => {
                        v.config = Pagina::new(chaves);
                        v.campos_config.clear();
                        v.config_erro = None;
                    }
                    Err(e) => v.config_erro = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Grava a diferença pela fonte e relê tudo; valor inválido não grava nada.
    fn salvar_config(&mut self, cx: &mut Context<Self>) {
        let Some(mudancas) = self.config.mudancas() else {
            return;
        };
        if mudancas.atualizar.is_empty() && mudancas.remover.is_empty() {
            return;
        }
        let Some(g) = self.t_gravar.iniciar() else {
            return;
        };
        let fonte = self.fonte_config.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move {
                    fonte.gravar(&mudancas)?;
                    fonte.ler()
                })
                .await;
            let _ = this.update(cx, |v, cx| {
                if !v.t_gravar.concluir(g) {
                    return;
                }
                match r {
                    Ok(chaves) => {
                        v.config = Pagina::new(chaves);
                        v.campos_config.clear();
                        v.config_erro = None;
                        v.config_salvo = true;
                    }
                    Err(e) => v.config_erro = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn escrever_campo(&self, i: usize, valor: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Some(campo)) = self.campos_config.get(i) {
            campo.update(cx, |c, cx| c.set_value(valor, window, cx));
        }
    }

    fn restaurar_config(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.config.restaurar(i);
        self.config_salvo = false;
        let valor = self.config.linhas()[i].rascunho.clone();
        self.escrever_campo(i, &valor, window, cx);
        cx.notify();
    }

    fn descartar_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.config.descartar();
        self.config_salvo = false;
        for i in 0..self.config.linhas().len() {
            let valor = self.config.linhas()[i].rascunho.clone();
            self.escrever_campo(i, &valor, window, cx);
        }
        cx.notify();
    }

    /// Um campo de texto por chave não booleana; criados na renderização, que é onde há `Window`.
    fn garantir_campos_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.config.linhas().len();
        if self.campos_config.len() == n {
            return;
        }
        self.campos_config.clear();
        for i in 0..n {
            let linha = &self.config.linhas()[i];
            if linha.chave.tipo == Tipo::Bool {
                self.campos_config.push(None);
                continue;
            }
            let inicial = linha.rascunho.clone();
            let campo = cx.new(|cx| InputState::new(window, cx));
            campo.update(cx, |c, cx| c.set_value(inicial, window, cx));
            cx.subscribe_in(&campo, window, move |v, campo, e: &InputEvent, _, cx| {
                if matches!(e, InputEvent::Change) {
                    let texto = campo.read(cx).value();
                    v.config.definir(i, &texto);
                    v.config_salvo = false;
                    cx.notify();
                }
            })
            .detach();
            self.campos_config.push(Some(campo));
        }
    }

    fn linha_de_config(&self, i: usize, cx: &mut Context<Self>) -> Option<SettingRow> {
        let l = &self.config.linhas()[i];
        let id = format!("cfg-{}", l.chave.chave);
        let rotulo = l.chave.rotulo.clone();
        let mut linha = match (l.chave.tipo, self.campos_config.get(i)) {
            (Tipo::Bool, _) => {
                let ligado = l.chave.tipo.normalizar(&l.rascunho).is_ok_and(|v| v == "1");
                let e = cx.entity();
                SettingRow::switch(id, rotulo, ligado).on_change(move |ligou, _, cx| {
                    e.update(cx, |v, cx| {
                        v.config.definir(i, if ligou { "1" } else { "0" });
                        v.config_salvo = false;
                        cx.notify();
                    });
                })
            }
            (Tipo::Int { min, max }, Some(Some(campo))) => {
                SettingRow::number(id, rotulo, campo, min, max)
            }
            (_, Some(Some(campo))) => SettingRow::text(id, rotulo, campo),
            _ => return None,
        };
        let origem = match l.chave.origem() {
            Origem::Padrao => SettingOrigin::Default,
            Origem::Arquivo => SettingOrigin::File,
            Origem::Ambiente => SettingOrigin::Env,
        };
        let e = cx.entity();
        linha = linha
            .key(l.chave.chave.clone())
            .description(l.chave.descricao.clone())
            .default_value(l.chave.padrao.clone())
            .origin(origem)
            .modified(self.config.modificado(i))
            .error_opt(self.config.erro(i))
            .on_reset(move |_, window, cx| {
                e.update(cx, |v, cx| v.restaurar_config(i, window, cx));
            });
        Some(linha)
    }

    fn tela_configuracoes(&self, cx: &mut Context<Self>) -> Page {
        let cabecalho = PageHeader::new("Configurações")
            .subtitle("Ajustes do Thanatos: os mesmos que o CLI lê")
            .description(
                "Valor do ambiente vence o arquivo e fica só leitura aqui; o resto grava no config.env do Hades.",
            );
        let mut pagina = Page::new("pagina-configuracoes").header(cabecalho);
        if let Some(e) = &self.config_erro {
            pagina = pagina.child(
                Card::new()
                    .title("Não foi possível ler ou gravar")
                    .child(e.clone()),
            );
        }
        if self.config.linhas().is_empty() {
            if self.t_config.carregando() {
                return pagina.child(self.esqueleto("config"));
            }
            return pagina;
        }
        let mut grupo = SettingsGroup::new("Thanatos").meta(vm::config::resumo(&self.config));
        for i in 0..self.config.linhas().len() {
            if let Some(linha) = self.linha_de_config(i, cx) {
                grupo = grupo.row(linha);
            }
        }
        let (salvar, descartar) = (cx.entity(), cx.entity());
        pagina.child(grupo).child(
            SettingsBar::new(self.config.pendentes())
                .saving(self.t_gravar.carregando())
                .saved(self.config_salvo)
                .on_save(move |_, _, cx| salvar.update(cx, |v, cx| v.salvar_config(cx)))
                .on_discard(move |_, window, cx| {
                    descartar.update(cx, |v, cx| v.descartar_config(window, cx));
                }),
        )
    }

    fn esqueleto(&self, id: &'static str) -> gpui::AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(Skeleton::new(format!("{id}-1")))
            .child(Skeleton::new(format!("{id}-2")))
            .child(Skeleton::new(format!("{id}-3")))
            .into_any_element()
    }

    fn rodape(&self) -> (String, String) {
        let esquerda = self.aviso.clone().unwrap_or_else(|| {
            if self.t_lista.carregando() || self.t_documento.carregando() {
                "carregando…".to_owned()
            } else {
                vm::rodape_da_lista(self.lista.len())
            }
        });
        let direita = match (&self.dir, &self.selecionado) {
            (Some(d), Some(id)) => format!("{}/{id}.json", d.display()),
            (Some(d), None) => d.display().to_string(),
            _ => String::new(),
        };
        (esquerda, direita)
    }

    fn rail(&self, cx: &mut Context<Self>) -> Rail {
        let entidade = cx.entity();
        let recolhimento = cx.entity();
        let item = |t: Tela| {
            let item = RailItem::new(t.rotulo()).icon(t.icone());
            if t == Tela::Postmortems {
                item.badge(self.lista.len().to_string())
            } else {
                item
            }
        };
        Rail::new([
            RailGroup::new(
                "Consulta",
                [
                    item(Tela::Postmortems),
                    item(Tela::Fontes),
                    item(Tela::Busca),
                    item(Tela::Citados),
                ],
            ),
            RailGroup::new("Geração", [item(Tela::Novo)]),
            RailGroup::new("Sistema", [item(Tela::Configuracoes)]),
        ])
        .brand(
            RailBrand::new("Thanatos")
                .icon(IconName::Skull)
                .subtitle("post-mortems"),
        )
        .stat(
            RailStat::new("Post-mortems", format!("{} gravados", self.lista.len()))
                .tone(Tone::Neutral),
        )
        .theme_toggle()
        .collapsed(self.recolhida)
        .on_collapse(move |recolher, _, cx| {
            recolhimento.update(cx, |v, cx| {
                v.recolhida = recolher;
                cx.notify();
            });
        })
        .selected(self.tela.rotulo())
        .on_select(move |rotulo, _, cx| {
            if let Some(t) = Tela::de_rotulo(rotulo) {
                entidade.update(cx, |v, cx| {
                    v.mudar_tela(t, cx);
                    cx.notify();
                });
            }
        })
    }

    fn tabela_da_lista(&self, cx: &mut Context<Self>) -> DataTable {
        let entidade = cx.entity();
        let colunas = COLUNAS_LISTA.iter().map(|n| {
            let alinhamento = if *n == "Lacunas" {
                Align::Numeric
            } else {
                Align::Start
            };
            (SharedString::from((*n).to_owned()), alinhamento)
        });
        let mut tabela = DataTable::new(colunas.collect::<Vec<_>>())
            .fill("lista-postmortems")
            .empty(consulta::vazio_do_filtro(&self.filtro_texto));
        let agora = agora_ms(&self.env);
        let visiveis = consulta::filtrar(&self.lista, &self.filtro_texto);
        for (pos, i) in visiveis.iter().enumerate() {
            let e = &self.lista[*i];
            tabela = tabela.row(
                consulta::celulas_lista(e, agora)
                    .into_iter()
                    .map(SharedString::from),
            );
            if self.selecionado.as_deref() == Some(e.id.as_str()) {
                tabela = tabela.selected(pos);
            }
        }
        tabela.on_select(move |i, _, cx| {
            entidade.update(cx, |v, cx| {
                v.selecionar(i, cx);
                cx.notify();
            });
        })
    }

    /// Coluna da lista: título com a contagem (`N de M` com filtro), o filtro e a tabela.
    fn coluna_da_lista(&self, cx: &mut Context<Self>) -> gpui::Div {
        let p = palette(cx);
        let mostrados = consulta::filtrar(&self.lista, &self.filtro_texto).len();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .min_h_0()
            .gap(px(space::SM))
            .w(relative(FRACAO_LISTA))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(space::SM))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Post-mortems"),
                    )
                    .child(
                        div()
                            .text_color(p.muted_fg)
                            .child(consulta::resumo_da_lista(
                                mostrados,
                                self.lista.len(),
                                &self.filtro_texto,
                            )),
                    ),
            )
            .child(TextField::new(&self.filtro))
            .child(self.tabela_da_lista(cx))
    }

    /// Cabeçalho do documento: linha de estado (correção, PRs, commits, lacunas, quando foi gerado) e o resumo.
    fn cabecalho_do_documento(&self, c: documento::Cabecalho, cx: &App) -> gpui::Div {
        let p = palette(cx);
        let mut estado = div()
            .flex()
            .flex_wrap()
            .gap(px(space::XS))
            .child(div().font_weight(FontWeight::MEDIUM).child(c.principal));
        for parte in c.resto {
            let cor = if parte.aviso { p.warn } else { p.muted_fg };
            estado = estado.child(div().text_color(cor).child(format!("· {}", parte.texto)));
        }
        let mut cabecalho = div().flex().flex_col().gap(px(space::SM)).child(estado);
        if !c.resumo.is_empty() {
            cabecalho = cabecalho.child(div().text_color(p.muted_fg).child(c.resumo));
        }
        cabecalho
    }

    fn painel_do_documento(&self, cx: &App) -> gpui::AnyElement {
        let Some(doc) = &self.documento else {
            let (titulo, dica) = if self.t_documento.carregando() {
                ("Carregando…", "Lendo o post-mortem.")
            } else {
                (
                    "Documento ilegível",
                    "O .json não pôde ser lido; o .md segue no disco.",
                )
            };
            if self.t_documento.carregando() {
                return self.esqueleto("documento").into_any_element();
            }
            return EmptyState::new(titulo).hint(dica).into_any_element();
        };
        let pm = &doc.postmortem;
        let caminho = doc.caminho_md.display().to_string();
        let cabecalho = documento::cabecalho(pm, agora_ms(&self.env));
        let mut coluna = div().flex().flex_col().min_w_0().gap(px(space::LG));
        let corpo = match &doc.markdown {
            Some(md) => MarkdownView::new(documento::sem_secoes(md)).into_any_element(),
            None => EmptyState::new("Sem .md")
                .hint("O .json existe, mas o .md foi removido.")
                .into_any_element(),
        };
        coluna = coluna.child(
            Card::new()
                .title(cabecalho.titulo.clone())
                .meta(pm.id.clone())
                .action(CopyButton::new("copiar-caminho", caminho).label("Copiar caminho"))
                .child(self.cabecalho_do_documento(cabecalho, cx)),
        );
        let linhas = documento::linhas_marcadas(pm, &chrono::Local);
        let linha: gpui::AnyElement = if linhas.is_empty() {
            EmptyState::new("Sem eventos na linha do tempo.").into_any_element()
        } else {
            LinhaDoTempo::new(linhas).into_any_element()
        };
        coluna
            .child(
                Card::new()
                    .title("Linha do tempo")
                    .meta("horário local")
                    .child(linha),
            )
            .child(Card::new().child(corpo))
            .into_any_element()
    }

    fn botoes_do_documento(&self, cx: &mut Context<Self>) -> (Button, Button) {
        let e = cx.entity();
        let mut refazer = Button::new("refazer", "Refazer").icon(IconName::RefreshCw);
        let mut editar = Button::new("editar", "Editar .md").icon(IconName::Pencil);
        match &self.documento {
            None => {
                refazer = refazer.disabled("nenhum documento aberto");
                editar = editar.disabled("nenhum documento aberto");
            }
            Some(doc) => {
                if self.t_criar.carregando() {
                    refazer = refazer.disabled("gerando…");
                } else {
                    let e = e.clone();
                    refazer = refazer.on_click(move |_, _, cx| {
                        e.update(cx, |v, cx| {
                            v.pedir_refazer();
                            cx.notify();
                        });
                    });
                }
                if doc.markdown.is_none() {
                    editar = editar.disabled("o .md foi removido");
                } else {
                    editar = editar.on_click(move |_, _, cx| e.update(cx, |v, cx| v.editar(cx)));
                }
            }
        }
        (refazer, editar)
    }

    fn tela_postmortems(&self, cx: &mut Context<Self>) -> Page {
        let (refazer, editar) = self.botoes_do_documento(cx);
        let cabecalho = PageHeader::new("Post-mortems")
            .subtitle("Documentos gravados a partir de PRs, intervalos e cards")
            .description(
                "Escolha um post-mortem na lista para ler o texto, a linha do tempo e o que cada fonte trouxe.",
            )
            .action(editar)
            .action(refazer)
            .action(
                Button::new("recarregar", "Recarregar")
                    .icon(IconName::RefreshCw)
                    .on_click({
                        let e = cx.entity();
                        move |_, _, cx| e.update(cx, |v, cx| v.recarregar(cx))
                    }),
            );
        let pagina = Page::new("pagina-postmortems").header(cabecalho);
        if self.lista.is_empty() {
            if self.t_lista.carregando() {
                return pagina.child(self.esqueleto("lista"));
            }
            return pagina.child(
                EmptyState::new("Nenhum post-mortem")
                    .hint("Rode `thanatos new <pr|intervalo|card>` para gerar o primeiro.")
                    .fill(),
            );
        }
        let corpo = div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(space::LG))
            .child(self.coluna_da_lista(cx))
            .child(
                div()
                    .id("documento")
                    .flex_1()
                    .min_w_0()
                    .overflow_y_scroll()
                    .child(self.painel_do_documento(cx)),
            );
        pagina.fill_child(corpo)
    }

    fn tela_novo(&self, cx: &mut Context<Self>) -> Page {
        let e = cx.entity();
        let modos = Segmented::new("modo", Modo::TODOS.map(Modo::rotulo))
            .selected(self.modo.indice())
            .on_select(move |i, window, cx| {
                e.update(cx, |v, cx| v.mudar_modo(Modo::de_indice(i), window, cx));
            });
        let campo = TextField::new(&self.campo)
            .label("Entrada")
            .error_opt(self.validacao.erro().map(str::to_owned));
        let mut gerar = Button::new("gerar", "Gerar").icon(IconName::Plus).primary();
        gerar = match self.motivo_sem_gerar() {
            Some(motivo) => gerar.disabled(motivo),
            None => {
                let e = cx.entity();
                gerar.on_click(move |_, _, cx| e.update(cx, |v, cx| v.gerar(cx)))
            }
        };
        let mut formulario = Card::new()
            .fill()
            .title("Novo post-mortem")
            .child(modos)
            .child(campo)
            .child(div().flex_1())
            .child(div().flex().gap(px(space::SM)).child(gerar));
        if let Some(id) = self.validacao.id() {
            formulario = formulario.child(format!("Será gravado como {id}."));
        }
        let mut coluna = Page::new("pagina-novo")
            .header(
                PageHeader::new("Novo")
                    .subtitle("Gera um post-mortem a partir de um PR, intervalo ou card")
                    .description(
                        "O texto sai de git, gh, do diário e da fonte externa; nada é gravado até você pedir.",
                    ),
            )
            .child(formulario);
        if self.t_criar.carregando() {
            coluna = coluna.child(
                Card::new().title("Gerando…").child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::SM))
                        .child(Spinner::new("gerando"))
                        .child(StatusBadge::new("coletando", Tone::Busy))
                        .child("git, gh, diário e fonte externa"),
                ),
            );
        }
        match &self.resultado {
            Some(Ok(c)) => {
                let linhas = novo::linhas_do_resultado(c);
                let mut bloco = TermBlock::new().copy("copiar-resultado", linhas.join("\n"));
                for l in linhas {
                    bloco = bloco.line(l);
                }
                coluna = coluna.child(Card::new().title("Gravado").child(bloco));
            }
            Some(Err(msg)) => {
                coluna = coluna.child(Card::new().title("Não gerou").child(msg.clone()));
            }
            None => {}
        }
        coluna
    }

    fn tela_busca(&self, cx: &mut Context<Self>) -> Page {
        let cabecalho = PageHeader::new("Busca")
            .subtitle("Procura um trecho no texto de todos os post-mortems")
            .description(
                "Sem caixa e sem expressão regular, como `hades thanatos search`: cada post-mortem aparece com a primeira linha que contém o termo.",
            );
        let mut buscar = Button::new("buscar", "Buscar")
            .icon(IconName::TextSearch)
            .primary();
        buscar = if self.dir.is_none() {
            buscar.disabled("projeto ainda não carregado")
        } else if self.t_busca.carregando() {
            buscar.loading(true)
        } else {
            let e = cx.entity();
            buscar.on_click(move |_, _, cx| e.update(cx, |v, cx| v.buscar(cx)))
        };
        let formulario = Card::new()
            .title("Termo")
            .child(TextField::new(&self.campo_busca))
            .child(div().flex().gap(px(space::SM)).child(buscar));
        let pagina = Page::new("pagina-busca")
            .header(cabecalho)
            .child(formulario);
        match &self.busca {
            None => pagina,
            Some(Err(e)) => pagina.child(Card::new().title("Não buscou").child(e.clone())),
            Some(Ok((termo, achados))) => {
                let entidade = cx.entity();
                let ids: Vec<String> = achados.iter().map(|h| h.id.clone()).collect();
                let colunas = COLUNAS_BUSCA
                    .iter()
                    .map(|n| (SharedString::from((*n).to_owned()), Align::Start));
                let mut tabela = DataTable::new(colunas.collect::<Vec<_>>())
                    .empty(consulta::resumo_da_busca(0, termo));
                for h in achados {
                    tabela = tabela.row(
                        consulta::celulas_busca(h)
                            .into_iter()
                            .map(SharedString::from),
                    );
                }
                tabela = tabela.on_select(move |i, _, cx| {
                    if let Some(id) = ids.get(i).cloned() {
                        entidade.update(cx, |v, cx| {
                            v.ir_para(id, cx);
                            cx.notify();
                        });
                    }
                });
                pagina.child(
                    Card::new()
                        .title("Resultados")
                        .meta(consulta::resumo_da_busca(achados.len(), termo))
                        .child(tabela),
                )
            }
        }
    }

    fn tela_citados(&self, cx: &mut Context<Self>) -> Page {
        let cabecalho = PageHeader::new("Citados")
            .subtitle("Arquivos já citados em post-mortem anterior")
            .description(
                "Os arquivos tocados pela branch, por uma PR ou dados à mão, conferidos contra os post-mortems gravados, como `hades thanatos cited`.",
            );
        let e = cx.entity();
        let modos = Segmented::new("modo-citados", ModoCitados::TODOS.map(ModoCitados::rotulo))
            .selected(self.modo_citados.indice())
            .on_select(move |i, window, cx| {
                e.update(cx, |v, cx| {
                    v.mudar_modo_citados(ModoCitados::de_indice(i), window, cx);
                });
            });
        let campo = TextField::new(&self.campo_citados)
            .label("Arquivos tocados")
            .error_opt(self.erro_citados);
        let mut conferir = Button::new("conferir", "Conferir")
            .icon(IconName::FolderSearch)
            .primary();
        conferir = if self.ctx.is_none() {
            conferir.disabled("projeto ainda não carregado")
        } else if self.t_citados.carregando() {
            conferir.loading(true)
        } else {
            let e = cx.entity();
            conferir.on_click(move |_, _, cx| e.update(cx, |v, cx| v.conferir_citados(cx)))
        };
        let formulario = Card::new()
            .title("De onde vêm os arquivos")
            .child(modos)
            .child(campo)
            .child(div().flex().gap(px(space::SM)).child(conferir));
        let pagina = Page::new("pagina-citados")
            .header(cabecalho)
            .child(formulario);
        match &self.citados {
            None => pagina,
            Some(Err(e)) => pagina.child(Card::new().title("Não conferiu").child(e.clone())),
            Some(Ok(r)) => {
                let resumo = consulta::resumo_dos_citados(r.tocados, r.citacoes.len());
                if r.citacoes.is_empty() {
                    return pagina.child(Card::new().title("Resultado").child(resumo));
                }
                let entidade = cx.entity();
                let ids: Vec<String> = r.citacoes.iter().map(|c| c.id.clone()).collect();
                let colunas = COLUNAS_CITADOS
                    .iter()
                    .map(|n| (SharedString::from((*n).to_owned()), Align::Start));
                let mut tabela = DataTable::new(colunas.collect::<Vec<_>>());
                for c in &r.citacoes {
                    tabela = tabela.row(
                        consulta::celulas_citados(c, &chrono::Local)
                            .into_iter()
                            .map(SharedString::from),
                    );
                }
                tabela = tabela.on_select(move |i, _, cx| {
                    if let Some(id) = ids.get(i).cloned() {
                        entidade.update(cx, |v, cx| {
                            v.ir_para(id, cx);
                            cx.notify();
                        });
                    }
                });
                pagina.child(
                    Card::new()
                        .title("Já citados")
                        .badge("leia antes de mexer", Tone::Warn)
                        .note(resumo)
                        .child(tabela),
                )
            }
        }
    }

    fn tela_fontes(&self) -> Page {
        let cabecalho = PageHeader::new("Fontes")
            .subtitle("O que cada fonte trouxe para o post-mortem aberto")
            .description("Métricas externas e lacunas ficam aqui; o texto do documento está em Post-mortems.");
        let coluna = Page::new("pagina-fontes").header(cabecalho);
        let Some(doc) = &self.documento else {
            return coluna.child(
                EmptyState::new("Nenhum post-mortem aberto")
                    .hint(
                        "Escolha um post-mortem em Post-mortems para ver o que cada fonte trouxe.",
                    )
                    .fill(),
            );
        };
        let pm = &doc.postmortem;
        let mut cartoes = div().flex().gap(px(space::MD)).min_w_0();
        for c in vm::cartoes_das_fontes(pm) {
            let mut cartao = Card::new().title(c.nome).badge(c.selo, c.tom).child(
                MetaList::new()
                    .label_width(96.0)
                    .row("Itens", c.resumo)
                    .row("Eventos", c.eventos.to_string())
                    .element(
                        "Linha do tempo",
                        Meter::new(c.participacao)
                            .tone(c.tom)
                            .value(format!("{:.0}%", c.participacao * 100.0)),
                    ),
            );
            if let Some(nota) = c.nota {
                cartao = cartao.note(nota);
            }
            cartoes = cartoes.child(div().flex().flex_col().flex_1().child(cartao.fill()));
        }
        let mut coluna = coluna.child(cartoes);
        let metricas = vm::linhas_das_metricas(pm);
        if !metricas.is_empty() {
            let mut bloco = TermBlock::new().copy("copiar-metricas", metricas.join("\n"));
            for m in metricas {
                bloco = bloco.line(m);
            }
            coluna = coluna.child(Card::new().title("Métricas da fonte externa").child(bloco));
        }
        let mut lacunas = Card::new().title("Lacunas").fill();
        if pm.gaps.is_empty() {
            lacunas = lacunas.child("Nenhuma lacuna registrada.");
        }
        for g in &pm.gaps {
            lacunas = lacunas.child(g.clone());
        }
        coluna.child(lacunas)
    }
}

impl ThanatosView {
    /// Miolo da tela atual, sem trilho nem barra de status.
    fn corpo(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.tela == Tela::Configuracoes {
            self.garantir_campos_config(window, cx);
        }
        match self.tela {
            Tela::Postmortems => self.tela_postmortems(cx).into_any_element(),
            Tela::Novo => self.tela_novo(cx).into_any_element(),
            Tela::Fontes => self.tela_fontes().into_any_element(),
            Tela::Busca => self.tela_busca(cx).into_any_element(),
            Tela::Citados => self.tela_citados(cx).into_any_element(),
            Tela::Configuracoes => self.tela_configuracoes(cx).into_any_element(),
        }
    }

    fn confirmar(&self, cx: &mut Context<Self>) -> Option<Confirm> {
        self.confirmacao.pendente().map(|id| {
            let (sim, nao) = (cx.entity(), cx.entity());
            Confirm::new(format!("Refazer {id}?"))
                .detail(AVISO_REFAZER)
                .target(
                    self.documento
                        .as_ref()
                        .map(|d| d.caminho_md.display().to_string())
                        .unwrap_or_default(),
                )
                .confirm_label("Refazer")
                .on_confirm(move |_, _, cx| {
                    sim.update(cx, |v, cx| {
                        v.refazer(cx);
                        cx.notify();
                    });
                })
                .on_cancel(move |_, _, cx| {
                    nao.update(cx, |v, cx| {
                        v.confirmacao.cancelar();
                        cx.notify();
                    });
                })
        })
    }

    /// Pede a confirmação de Refazer do documento aberto, como o botão.
    fn pedir_refazer(&mut self) {
        if self.t_criar.carregando() {
            return;
        }
        if let Some(id) = self.documento.as_ref().map(|d| d.postmortem.id.clone()) {
            self.confirmacao.pedir(&id);
        }
    }
}

impl Render for ThanatosView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let (esquerda, direita) = self.rodape();
        let rail = self.rail(cx);
        let corpo = self.corpo(window, cx);
        let confirmar = self.confirmar(cx);
        div()
            .id("thanatos")
            .track_focus(&self.foco)
            .on_key_down(cx.listener(|v, ev: &KeyDownEvent, window, cx| {
                if matches!(
                    v.tela,
                    Tela::Novo | Tela::Configuracoes | Tela::Busca | Tela::Citados
                ) || v.digitando(window, cx)
                {
                    return;
                }
                if let Some(t) = vm::tela_da_tecla(&ev.keystroke.key) {
                    v.mudar_tela(t, cx);
                    cx.notify();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .text_color(p.fg)
            .child(div().flex_1().flex().min_h_0().child(rail).child(corpo))
            .child(
                StatusBar::new(esquerda, direita)
                    .version(concat!("thanatos ", env!("CARGO_PKG_VERSION"))),
            )
            .children(confirmar)
    }
}

impl FerramentaEmbutida for ThanatosView {
    /// Ambiente e pasta do projeto.
    type Ambiente = (Env, PathBuf);

    fn info() -> FerramentaInfo {
        vm::INFO
    }

    fn embutida(
        (env, cwd): (Env, PathBuf),
        foco: Option<&str>,
        opts: Embutida,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        ThanatosView::iniciar(cx);
        let mut v = ThanatosView::new(env, cwd, cx.focus_handle(), window, cx);
        v.opts = opts;
        let tela = vm::tela_embutida(foco, opts);
        if tela != v.tela {
            v.mudar_tela(tela, cx);
        }
        v
    }

    fn render_tela(
        &mut self,
        tela: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let tela = vm::tela_embutida(Some(tela), self.opts);
        if tela != self.tela {
            self.mudar_tela(tela, cx);
        }
        let corpo = self.corpo(window, cx);
        let confirmar = self.confirmar(cx);
        div()
            .size_full()
            .flex()
            .min_h_0()
            .child(corpo)
            .children(confirmar)
            .into_any_element()
    }

    fn executar(&mut self, comando: &str, _window: &mut Window, cx: &mut Context<Self>) {
        match comando {
            vm::CMD_RECARREGAR => self.recarregar(cx),
            vm::CMD_EDITAR => self.editar(cx),
            vm::CMD_REFAZER => self.pedir_refazer(),
            vm::CMD_NOVO => self.mudar_tela(Tela::Novo, cx),
            vm::CMD_BUSCAR => self.mudar_tela(Tela::Busca, cx),
            vm::CMD_CITADOS => self.mudar_tela(Tela::Citados, cx),
            _ => return,
        }
        cx.notify();
    }
}

pub fn abrir_janela(cx: &mut App) {
    abrir_janela_em(cx, Tela::Postmortems);
}

/// Abre a janela já na tela pedida (`--tela`).
pub fn abrir_janela_em(cx: &mut App, tela: Tela) {
    let aberta = cx.open_window(gpui::WindowOptions::default(), |window, cx| {
        window.set_window_title(crate::NOME);
        let cwd = std::env::current_dir().unwrap_or_default();
        let view: Entity<ThanatosView> = cx.new(|cx| {
            ThanatosView::iniciar(cx);
            let mut v = ThanatosView::new(Env::from_process(), cwd, cx.focus_handle(), window, cx);
            if tela != Tela::Postmortems {
                v.mudar_tela(tela, cx);
            }
            v
        });
        view
    });
    if aberta.is_err() {
        cx.quit();
    }
}
