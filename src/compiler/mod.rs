pub mod enumerate;
pub mod formula;
pub mod paragraph;
pub mod resource_insertion;
pub mod script;
pub mod title;
pub mod utils;

use crate::{
    compiler::{
        enumerate::Enumerate,
        formula::Formula,
        paragraph::Paragraph,
        resource_insertion::ResourceInsertion,
        script::{Script, ScriptStyle},
        title::Title,
    },
    data::ParseData,
    rdocx_decl::{
        self,
        document::{self, StyleAdd},
        paragraph::Alignment,
        run,
        utils::{
            Color, Length,
            border::{self, Border},
        },
    },
};
use futures::StreamExt;
use futures::future::join_all;
use itertools::MultiUnzip;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};
use sugar::hashmap;
use tracing::warn;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Cash {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleCtx {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ctx {
    style_ctx: Option<StyleCtx>,
    //enumerate_level: Option<(Option<String>, u32)>,
}

trait Compile<T, R = Option<ResultCompile>> {
    fn compile(
        &self,
        compiler: &Compiler,
        ast: &T,
        ctx: &Ctx,
        local_ctx: &serde_json::Value,
        cash: Arc<RwLock<Cash>>,
    ) -> impl Future<Output = R>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseCompilerData<D> {
    pub data: Option<D>,
    pub ctx: Option<Ctx>,
    pub local_ctx: Option<serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct BaseCompilerDataRef<'a, D> {
    pub data: Option<&'a D>,
    pub ctx: Option<&'a Ctx>,
    pub local_ctx: Option<&'a serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseCompiler<S, D> {
    pub style: ScriptStyle<S>,
    pub data: BaseCompilerData<D>,
}

#[derive(Debug)]
pub enum Error {
    NoSuitableStyle(ParseData),
    ScriptError(script::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NoScriptError {
    NoSuitableStyle(ParseData),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Integration {
    Url(String),
    Path(PathBuf),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Compiler {
    pub editor: Option<Script>,
    pub doc_style: document::Style,
    pub titles: Vec<Title>,
    pub paragraphs: Vec<Paragraph>,
    pub enumerates: Vec<Enumerate>,
    pub formulas: Vec<Formula>,
    pub resource_insertion: Vec<ResourceInsertion>,
}

impl Default for Compiler {
    fn default() -> Self {
        Self {
            editor: None,
            doc_style: document::Style::default(),
            paragraphs: vec![Paragraph {
                data: BaseCompilerData::none(),
                style: paragraph::Style {
                    rdocx_style: rdocx_decl::paragraph::Style::default(),
                }
                .into(),
            }],
            titles: vec![
                Title {
                    data: title::Data { level: 1 }.into(),
                    style: title::Style {
                        rdocx_style: rdocx_decl::paragraph::Style::default()
                            .alignment(Some(rdocx_decl::paragraph::Alignment::Center))
                            .borders(hashmap! {
                                border::Edge::Top => Border {color: Color::Hex("#000000".into()),size: Length::Pt(15.),style: border::BorderStyle::DotDash,},
                                border::Edge::Bottom => Border {color: Color::Hex("#0000ff".into()),size: Length::Pt(15.),style: border::BorderStyle::DotDash,},
                                border::Edge::Left => Border {color: Color::Hex("#00ff00".into()),size: Length::Pt(15.),style: border::BorderStyle::DotDash,},
                                border::Edge::Right => Border {color: Color::Hex("#00ffff".into()),size: Length::Pt(15.),style: border::BorderStyle::DotDash,},
                                border::Edge::Between => Border {color: Color::Hex("#ff0000".into()),size: Length::Pt(15.),style: border::BorderStyle::DotDash,},
                                border::Edge::Bar => Border {color: Color::Hex("#ff00ff".into()),size: Length::Pt(15.),style: border::BorderStyle::DotDash,},
                            })
                            .base_run(Some(
                                run::Style::default()
                                    .size(Some(Length::Pt(20.)))
                                    .bold(Some(true)),
                            ))
                            .keep_with_next(Some(true)).keep_together(Some(true)),
                    }
                    .into(),
                },
                Title {
                    data: title::Data { level: 2 }.into(),
                    style: title::Style {
                        rdocx_style: rdocx_decl::paragraph::Style::default()
                            .alignment(Some(rdocx_decl::paragraph::Alignment::Center))
                            .base_run(Some(
                                run::Style::default()
                                    .size(Some(Length::Pt(20.)))
                                    .bold(Some(true)),
                            )).keep_with_next(Some(true)).keep_together(Some(true)),
                    }
                    .into(),
                },
                Title {
                    data: title::Data { level: 3 }.into(),
                    style: title::Style {
                        rdocx_style: rdocx_decl::paragraph::Style::default().base_run(Some(
                            run::Style::default()
                                .size(Some(Length::Pt(15.)))
                                .bold(Some(true)),
                        )).keep_with_next(Some(true)).keep_together(Some(true)),
                    }
                    .into(),
                },
                Title {
                    data: BaseCompilerData::none(),
                    style: title::Style {
                        rdocx_style: rdocx_decl::paragraph::Style::default().base_run(Some(
                            run::Style::default()
                                .size(Some(Length::Pt(12.)))
                                .bold(Some(true)),
                        )).keep_with_next(Some(true)).keep_together(Some(true)),
                    }
                    .into(),
                },
            ],
            enumerates: vec![Enumerate {
                data: BaseCompilerData::none(),
                style: enumerate::Style {
                    rdocx_style: vec![],
                }
                .into(),
            }],
            formulas: vec![Formula{data: BaseCompilerData::none(), style: formula::Style{rdocx_style: rdocx_decl::paragraph::Style::default()}.into()}],
            resource_insertion: vec![
                ResourceInsertion{
                    data: BaseCompilerData::none(),
                    style: resource_insertion::Style{
                        rdocx_style_for_caption: rdocx_decl::paragraph::Style::default().alignment(Some(Alignment::Center)),
                        rdocx_style_for_image: rdocx_decl::paragraph::Style::default().alignment(Some(Alignment::Center)).keep_with_next(Some(true)).keep_together(Some(true)),
                        dpi: 300,
                    }.into()
                }
            ],
        }
    }
}

impl Compiler {
    pub fn load(path: &Path) -> Self {
        File::open(path)
            .map_err(|err| Box::new(err) as Box<dyn std::error::Error>)
            .and_then(|file| {
                serde_saphyr::from_reader::<_, Self>(file)
                    .map_err(|err| Box::new(err) as Box<dyn std::error::Error>)
            })
            .map_err(|err| {
                warn!("Load compiler error ({path:?}): {err:?}");
                err
            })
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultCompile<E = Error> {
    pub content: Vec<rdocx_decl::document::Content>,
    pub style: Option<rdocx_decl::document::Style>,
    pub errors: Vec<E>,
}

impl Compile<ParseData, ResultCompile> for Compiler {
    async fn compile(
        &self,
        compiler: &Compiler,
        ast: &ParseData,
        ctx: &Ctx,
        local_ctx: &serde_json::Value,
        cash: Arc<RwLock<Cash>>,
    ) -> ResultCompile {
        match ast {
            ParseData::List(list) => {
                let (contents, style, errs): (Vec<_>, Vec<_>, Vec<_>) =
                    join_all(list.iter().map(|parse_data| {
                        let cash = cash.clone();
                        async move {
                            <Compiler as Compile<ParseData, ResultCompile>>::compile(
                                self,
                                compiler,
                                parse_data,
                                ctx,
                                Default::default(),
                                cash,
                            )
                            .await
                            .into()
                        }
                    }))
                    .await
                    .into_iter()
                    .multiunzip();

                ResultCompile {
                    content: contents.concat(),
                    style: style
                        .into_iter()
                        .fold(None, |result, style| result.add(style)),
                    errors: errs.into_iter().flatten().collect(),
                }
            }
            ParseData::Title(title) => Box::pin(
                futures::stream::iter(self.titles.iter()).filter_map(|title_compiler| {
                    title_compiler.compile(compiler, title, ctx, local_ctx, cash.clone())
                }),
            )
            .next()
            .await
            .unwrap_or_else(|| {
                ResultCompile::from_errors(vec![Error::NoSuitableStyle(ast.clone())])
            }),
            ParseData::Paragraph(paragraph) => {
                Box::pin(futures::stream::iter(self.paragraphs.iter()).filter_map(
                    |paragraph_compiler: &BaseCompiler<paragraph::Style, paragraph::Data>| {
                        paragraph_compiler.compile(
                            compiler,
                            paragraph,
                            ctx,
                            local_ctx,
                            cash.clone(),
                        )
                    },
                ))
                .next()
                .await
                .unwrap_or_else(|| {
                    ResultCompile::from_errors(vec![Error::NoSuitableStyle(ast.clone())])
                })
            }
            ParseData::PhantomNewLine => ResultCompile::empty(),
            ParseData::Enumerate(enumerate) => Box::pin(
                futures::stream::iter(self.enumerates.iter()).filter_map(|enumerate_compiler| {
                    enumerate_compiler.compile(compiler, enumerate, ctx, local_ctx, cash.clone())
                }),
            )
            .next()
            .await
            .unwrap_or_else(|| {
                ResultCompile::from_errors(vec![Error::NoSuitableStyle(ast.clone())])
            }),
            ParseData::Formula(formula) => Box::pin(
                futures::stream::iter(self.formulas.iter()).filter_map(|formula_compiler| {
                    formula_compiler.compile(compiler, formula, ctx, local_ctx, cash.clone())
                }),
            )
            .next()
            .await
            .unwrap_or_else(|| {
                ResultCompile::from_errors(vec![Error::NoSuitableStyle(ast.clone())])
            }),
            ParseData::Comments(_comments) => ResultCompile::empty(),
            ParseData::ResourceInsertion(resource_insertion) => Box::pin(
                futures::stream::iter(self.resource_insertion.iter()).filter_map(
                    |resource_insertion_compiler| {
                        resource_insertion_compiler.compile(
                            compiler,
                            resource_insertion,
                            ctx,
                            local_ctx,
                            cash.clone(),
                        )
                    },
                ),
            )
            .next()
            .await
            .unwrap_or_else(|| {
                ResultCompile::from_errors(vec![Error::NoSuitableStyle(ast.clone())])
            }),
            ParseData::Ctx(ast, local_ctx) => {
                Box::pin(<Compiler as Compile<ParseData, ResultCompile>>::compile(
                    self, compiler, ast, ctx, local_ctx, cash,
                ))
                .await
            }
            _ => todo!("Not supported: {ast:#?}"),
        }
    }
}

impl Compiler {
    pub async fn compile(&self, ast: ParseData) -> (rdocx_decl::document::Document, Vec<Error>) {
        let cash = Arc::new(RwLock::new(Cash::default()));
        let (ast, editor_errors) = if let Some(script) = &self.editor {
            script.editor(ast, cash.clone()).await
        } else {
            (ast.clone(), vec![])
        };
        let result = <Compiler as Compile<ParseData, ResultCompile>>::compile(
            self,
            self,
            &ast,
            &Ctx::default(),
            &Default::default(),
            cash,
        )
        .await;
        (
            rdocx_decl::document::Document {
                contents: result.content,
                stile: result
                    .style
                    .map(|style| self.doc_style.clone().add(style))
                    .unwrap_or(self.doc_style.clone()),
            },
            result
                .errors
                .into_iter()
                .chain(editor_errors.into_iter().map(Error::ScriptError))
                .collect(),
        )
    }
}

impl<'a, D: PartialEq<D>> PartialEq<BaseCompilerData<D>> for BaseCompilerDataRef<'a, D> {
    fn eq(&self, other: &BaseCompilerData<D>) -> bool {
        let data = self
            .data
            .as_ref()
            .zip(other.data.as_ref())
            .is_none_or(|(d, od)| *d == od);

        let ctx = self
            .ctx
            .as_ref()
            .zip(other.ctx.as_ref())
            .is_none_or(|(d, od)| *d == od);
        
        let local_ctx = self
            .local_ctx
            .as_ref()
            .zip(other.local_ctx.as_ref())
            .is_none_or(|(d, od)| *d == od);

        data && ctx && local_ctx
    }
}

impl<'a, D> BaseCompilerDataRef<'a, D> {
    fn new(data: &'a D, ctx: &'a Ctx, local_ctx: &'a serde_json::Value) -> Self {
        Self {
            data: Some(data),
            ctx: Some(ctx),
            local_ctx: Some(local_ctx),
        }
    }
}

impl<D> BaseCompilerData<D> {
    fn none() -> Self {
        Self {
            data: None,
            ctx: None,
            local_ctx: None,
        }
    }
}

impl<D> From<D> for BaseCompilerData<D> {
    fn from(value: D) -> Self {
        Self {
            data: Some(value),
            ctx: None,
            local_ctx: None,
        }
    }
}

impl Ctx {
    // pub fn add_enumerate_level(&mut self, new_name: Option<String>) {
    //     if let Some((name, level)) =  self.enumerate_level.as_mut() {
    //         *name = new_name;
    //         *level += 1;
    //     } else {
    //         self.enumerate_level = Some((new_name, 1))
    //     }
    // }
}

impl ResultCompile {
    pub fn empty() -> Self {
        Self {
            content: vec![],
            style: None,
            errors: vec![],
        }
    }

    pub fn from_content(content: Vec<rdocx_decl::document::Content>) -> Self {
        Self {
            content,
            style: None,
            errors: vec![],
        }
    }

    pub fn from_style(style: Option<rdocx_decl::document::Style>) -> Self {
        Self {
            content: vec![],
            style,
            errors: vec![],
        }
    }

    pub fn from_errors(errors: Vec<Error>) -> Self {
        Self {
            content: vec![],
            style: None,
            errors,
        }
    }

    pub fn concat(self, value: Self) -> Self {
        Self {
            content: [self.content, value.content].concat(),
            style: self.style.add(value.style),
            errors: [self.errors, value.errors].into_iter().flatten().collect(),
        }
    }
}

impl From<ResultCompile>
    for (
        Vec<rdocx_decl::document::Content>,
        Option<rdocx_decl::document::Style>,
        Vec<Error>,
    )
{
    fn from(value: ResultCompile) -> Self {
        (value.content, value.style, value.errors)
    }
}

impl<E> ResultCompile<E> {
    pub fn map_err<E2>(self, f: impl FnMut(E) -> E2) -> ResultCompile<E2> {
        ResultCompile {
            content: self.content,
            style: self.style,
            errors: self.errors.into_iter().map(f).collect(),
        }
    }
}

impl TryFrom<Error> for NoScriptError {
    type Error = ();

    fn try_from(value: Error) -> Result<Self, Self::Error> {
        match value {
            Error::NoSuitableStyle(a) => Ok(NoScriptError::NoSuitableStyle(a)),
            Error::ScriptError(_error) => Err(()),
        }
    }
}
