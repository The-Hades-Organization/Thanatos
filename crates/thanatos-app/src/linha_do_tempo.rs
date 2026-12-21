//! Linha do tempo com o fio do incidente (`LinhaDoTempo`, `kit/panel/ui/pages/thanatos.tsx:59`): inteiro antes do
//! início da contagem, tracejado na cor de perigo até a correção e medido depois dela. O `Timeline` do Hades-UI v0.3.1
//! não tem o fio nem as marcas de corte e de correção; fica aqui até subir para a lib.

use gpui::{
    App, FontWeight, Hsla, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px,
};
use hades_ui::components::StatusBadge;
use hades_ui::icons::{Icon, IconName};
use hades_ui::palette;
use hades_ui::tokens::{FONT_MONO, Palette, size, space};

use crate::vm::documento::{LinhaMarcada, Marca, Trecho};

const COLUNA_HORA: f32 = 88.0;
const COLUNA_FIO: f32 = 20.0;
/// Altura do fio acima da marca; a marca fica centrada nesse ponto.
const TOPO: f32 = 16.0;
const TRACO: f32 = 3.0;
const VAO: f32 = 4.0;
/// Traços que cabem em qualquer linha; o que sobra é cortado.
const TRACOS: usize = 40;

#[derive(IntoElement)]
pub struct LinhaDoTempo {
    linhas: Vec<LinhaMarcada>,
}

impl LinhaDoTempo {
    pub fn new(linhas: Vec<LinhaMarcada>) -> Self {
        Self { linhas }
    }
}

fn esmaecida(c: Hsla, a: f32) -> Hsla {
    Hsla { a: c.a * a, ..c }
}

/// Um trecho do fio entre `topo` e `fim` (`None`: até o pé da linha).
fn fio(p: &Palette, trecho: Trecho, topo: f32, altura: Option<f32>) -> gpui::Div {
    let mut d = div()
        .absolute()
        .top(px(topo))
        .left(px(COLUNA_FIO / 2.0 - 0.5))
        .w(px(1.0));
    d = match altura {
        Some(h) => d.h(px(h)),
        None => d.bottom_0(),
    };
    match trecho {
        Trecho::Antes => d.bg(p.border_strong),
        Trecho::Depois => d.bg(esmaecida(p.fg, 0.7)),
        Trecho::Vao => d
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(VAO))
            .children((0..TRACOS).map(|_| div().flex_none().w(px(1.0)).h(px(TRACO)).bg(p.bad))),
    }
}

fn marca(p: &Palette, m: Marca) -> gpui::AnyElement {
    let (lado, cor) = match m {
        Marca::Corte => {
            return div()
                .absolute()
                .top(px(TOPO - 7.0))
                .left(px(COLUNA_FIO / 2.0 - 7.0))
                .bg(p.card)
                .child(Icon::new(IconName::GitBranch).size(px(14.0)).color(p.bad))
                .into_any_element();
        }
        Marca::Correcao => (8.0, p.fg),
        Marca::Evento => (6.0, p.muted_fg),
    };
    div()
        .absolute()
        .top(px(TOPO - lado / 2.0))
        .left(px(COLUNA_FIO / 2.0 - lado / 2.0))
        .size(px(lado))
        .bg(cor)
        .into_any_element()
}

impl RenderOnce for LinhaDoTempo {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let mut lista = div()
            .flex()
            .flex_col()
            .text_color(p.fg)
            .text_size(px(size::BODY));
        for l in self.linhas {
            let mut trilho = div().relative().flex_none().w(px(COLUNA_FIO));
            if let Some(t) = l.acima {
                trilho = trilho.child(fio(&p, t, 0.0, Some(TOPO)));
            }
            if let Some(t) = l.abaixo {
                trilho = trilho.child(fio(&p, t, TOPO, None));
            }
            trilho = trilho.child(marca(&p, l.marca));
            let mut texto = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(space::SM))
                .flex_1()
                .min_w_0()
                .py(px(space::SM));
            if l.marca == Marca::Corte {
                texto = texto
                    .text_color(p.bad)
                    .font_weight(FontWeight::MEDIUM)
                    .child(l.texto);
            } else {
                if let Some((rotulo, tom)) = l.origem {
                    texto = texto.child(StatusBadge::new(rotulo, tom));
                }
                texto = texto.child(l.texto);
                if let Some(c) = l.corrigido_em {
                    texto = texto.child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("· {c}")),
                    );
                }
            }
            lista = lista.child(
                div()
                    .flex()
                    .gap(px(space::MD))
                    .child(
                        div()
                            .flex_none()
                            .w(px(COLUNA_HORA))
                            .pt(px(TOPO - 9.0))
                            .flex()
                            .justify_end()
                            .text_size(px(size::META))
                            .text_color(p.muted_fg)
                            .font_family(FONT_MONO)
                            .child(l.quando),
                    )
                    .child(trilho)
                    .child(texto),
            );
        }
        lista
    }
}
