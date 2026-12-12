use crate::compiler::utils::text_compile;
use crate::compiler::{Compile, Compiler, Integration, NoScriptError, ResultCompile};
use crate::data::{ParseData, TextVariants};
use code_exec::anyhow_runner::AnyhowRunner;
use code_exec::boxed_run_script::BoxedRunScript;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::{Arc, RwLock};
use sugar::hashmap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Script {
    Rhai(String),
    File(Integration),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScriptStyle<S> {
    Script(Script),
    Style(S),
}

#[derive(Debug)]
pub enum Error {
    ScriptError(Value),
    Rhai(anyhow::Error),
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
        cash: Arc<RwLock<super::Cash>>,
    ) -> ScriptStyleResult<S> {
        match self {
            ScriptStyle::Script(script) => {
                ScriptStyleResult::Result(script.compile(compiler, ast, data, cash).await)
            }
            ScriptStyle::Style(style) => ScriptStyleResult::Style(style.clone()),
        }
    }
}

impl Script {
    pub async fn editor<T: Serialize + DeserializeOwned + Clone>(
        &self,
        ast: T,
        _cash: Arc<RwLock<super::Cash>>,
    ) -> (T, Vec<Error>) {
        let (runner, script): (
            Box<dyn BoxedRunScript<Script = String, Error = anyhow::Error>>,
            _,
        ) = match self {
            Script::Rhai(script) => (
                Box::new(AnyhowRunner(code_exec::rhai_runner::RhaiRunner::default())) as _,
                script,
            ),
            Script::File(_) => todo!(),
        };

        runner
            .boxed_run_script(
                script.clone(),
                hashmap! {
                    "ast".to_owned() => json!(ast),
                },
            )
            .await
            .map(|values| {
                serde_json::from_value(values.get_result())
                    .map(|(ast, errs): (_, serde_json::Value)| {
                        (
                            ast,
                            if errs.is_null() {
                                vec![]
                            } else if let Some(errs) = errs.as_array() {
                                errs.iter().cloned().map(Error::ScriptError).collect()
                            } else {
                                vec![Error::ScriptError(errs)]
                            },
                        )
                    })
                    .unwrap_or_else(|err| (ast.clone(), vec![Error::ParceResult(err)]))
            })
            .unwrap_or_else(|err| (ast.clone(), vec![Error::Rhai(err)]))
    }

    pub async fn compile<T: Serialize, D: Serialize>(
        &self,
        compiler: &Compiler,
        ast: &T,
        data: &D,
        _cash: Arc<RwLock<super::Cash>>,
    ) -> ResultCompile {
        let (runner, script): (
            Box<dyn BoxedRunScript<Script = String, Error = anyhow::Error>>,
            _,
        ) = match self {
            Script::Rhai(script) => (
                Box::new(AnyhowRunner(code_exec::rhai_runner::RhaiRunner {
                    engine: Self::rhai_engine(),
                })) as _,
                script,
            ),
            Script::File(_) => todo!(),
        };
        runner
            .boxed_run_script(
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
                ResultCompile::from_errors(vec![crate::compiler::Error::ScriptError(Error::Rhai(
                    err,
                ))])
            })
    }

    fn rhai_engine() -> rhai::Engine {
        let mut result = rhai::Engine::new();
        result
            .register_fn(
                "ast_compile",
                |compiler: rhai::Dynamic, ast: rhai::Dynamic| {
                    let compiler: Compiler = rhai::serde::from_dynamic(&compiler)?;
                    let ast: ParseData = rhai::serde::from_dynamic(&ast)?;

                    rhai::serde::to_dynamic(
                        tokio::task::block_in_place(|| {
                            tokio::runtime::Handle::current().block_on(<Compiler as Compile<
                                ParseData,
                                ResultCompile,
                            >>::compile(
                                &compiler,
                                &compiler,
                                &ast,
                                &super::Ctx::default(),
                                &Default::default(),
                                Arc::new(RwLock::new(super::Cash::default())),
                            ))
                        })
                        .map_err(|err| {
                            <NoScriptError as TryFrom<super::Error>>::try_from(err).unwrap()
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
    }
}

impl<S> From<S> for ScriptStyle<S> {
    fn from(value: S) -> Self {
        Self::Style(value)
    }
}
