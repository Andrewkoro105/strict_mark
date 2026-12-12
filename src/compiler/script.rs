use crate::compiler::utils::text_compile;
use crate::compiler::{Compile, Compiler, Integration, NoScriptError, ResultCompile};
use crate::data::{ParseData, TextVariants};
use code_exec::run_script::RunScript;
use rhai::EvalAltResult;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::{Arc, RwLock};
use sugar::hashmap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Script {
    Rhai(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScriptStyle<S> {
    Script(Script),
    File(Integration),
    Style(S),
}

#[derive(Debug)]
pub enum Error {
    ScriptError(Value),
    Rhai(Box<EvalAltResult>),
    ParceResult(serde_json::Error),
}

pub enum ScriptStyleResult<S> {
    Style(S),
    Result(ResultCompile),
}

impl<S> ScriptStyleResult<S> {
    pub async fn unwrap_or_else<F>(self, op: F) -> ResultCompile
    where
        F: AsyncFnOnce(S) -> ResultCompile,
    {
        match self {
            Self::Style(s) => op(s).await,
            Self::Result(r) => r,
        }
    }
}

impl<S: Clone> ScriptStyle<S> {
    pub async fn compile<T: Serialize, D: Serialize>(
        &self,
        compiler: &Compiler,
        ast: &T,
        data: &D,
        _cash: Arc<RwLock<super::Cash>>,
    ) -> ScriptStyleResult<S> {
        match self {
            ScriptStyle::Script(script) => ScriptStyleResult::Result(match script {
                Script::Rhai(script) => code_exec::rhai_runner::RhaiRunner {
                    engine: {
                        let mut result = rhai::Engine::new();
                        result
                            .register_fn(
                                "ast_compile",
                                |compiler: rhai::Dynamic, ast: rhai::Dynamic| {
                                    let compiler: Compiler = rhai::serde::from_dynamic(&compiler)?;
                                    let ast: ParseData = rhai::serde::from_dynamic(&ast)?;

                                    rhai::serde::to_dynamic(
                                        tokio::task::block_in_place(|| {
                                            tokio::runtime::Handle::current()
                                                .block_on(<Compiler as Compile<
                                                ParseData,
                                                ResultCompile,
                                            >>::compile(
                                                &compiler,
                                                &compiler,
                                                &ast,
                                                &super::Ctx { style_ctx: None },
                                                Arc::new(RwLock::new(super::Cash::default())),
                                            ))
                                        })
                                        .map_err(|err| {
                                            <NoScriptError as TryFrom<super::Error>>::try_from(err)
                                                .unwrap()
                                        }),
                                    )
                                },
                            )
                            .register_fn("text_compile", |ast: rhai::Dynamic| {
                                let ast: TextVariants = rhai::serde::from_dynamic(&ast)?;
                                rhai::serde::to_dynamic(tokio::task::block_in_place(|| {
                                    tokio::runtime::Handle::current().block_on(text_compile(&ast))
                                }))
                            });
                        result
                    },
                }
                .run_script(
                    script.clone(),
                    hashmap! {
                        "compiler".to_owned() => json!(compiler),
                        "ast".to_owned() => json!(ast),
                        "data".to_owned() => json!(data),
                    },
                )
                .await
                .map(|values| {
                    serde_json::from_value(values.get_result())
                        .map(|result: ResultCompile<Value>| {
                            result.map_err(|err| {
                                crate::compiler::Error::ScriptError(Error::ScriptError(err))
                            })
                        })
                        .unwrap_or_else(|err| {
                            ResultCompile::from_errors(vec![crate::compiler::Error::ScriptError(
                                Error::ParceResult(err),
                            )])
                        })
                })
                .unwrap_or_else(|err| {
                    ResultCompile::from_errors(vec![crate::compiler::Error::ScriptError(
                        Error::Rhai(err),
                    )])
                }),
            }),
            ScriptStyle::File(_) => todo!(),
            ScriptStyle::Style(style) => ScriptStyleResult::Style(style.clone()),
        }
    }
}

impl<S> From<S> for ScriptStyle<S> {
    fn from(value: S) -> Self {
        Self::Style(value)
    }
}

impl From<Box<EvalAltResult>> for Error {
    fn from(value: Box<EvalAltResult>) -> Self {
        Self::Rhai(value)
    }
}
