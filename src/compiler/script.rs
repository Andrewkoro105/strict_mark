use crate::compiler::{Integration, ResultCompile};
use code_exec::run_script::RunScript;
use rhai::EvalAltResult;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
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
        ast: &T,
        data: &D,
    ) -> ScriptStyleResult<S> {
        match self {
            ScriptStyle::Script(script) => ScriptStyleResult::Result(match script {
                Script::Rhai(script) => code_exec::rhai_runner::RhaiRunner::default()
                    .run_script(
                        script.clone(),
                        hashmap! {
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
                                ResultCompile::from_errors(vec![
                                    crate::compiler::Error::ScriptError(Error::ParceResult(err)),
                                ])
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
