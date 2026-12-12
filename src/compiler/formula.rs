use std::sync::{Arc, RwLock};

use crate::{
    compiler::{BaseCompiler, BaseCompilerDataRef, Compile, Compiler, Ctx, ResultCompile},
    data,
    rdocx_decl::{
        self,
        equation::{Equation, EquationType},
    },
};
use futures::future::OptionFuture;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Style {
    pub rdocx_style: rdocx_decl::paragraph::Style,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Data {}

pub type Formula = BaseCompiler<Style, Data>;

impl Compile<data::Formula> for Formula {
    async fn compile(
        &self,
        compiler: &Compiler,
        ast: &data::Formula,
        ctx: &Ctx,
        local_ctx: &serde_json::Value,
        cash: Arc<RwLock<super::Cash>>,
    ) -> Option<ResultCompile> {
        OptionFuture::from(
            BaseCompilerDataRef::new(&Data {}, ctx, local_ctx)
                .eq(&self.data)
                .then_some(async move {
                    self.style
                        .compile(compiler, ast, &self.data, cash.clone())
                        .await
                        .unwrap_or_else(|style: Style| async move {
                            ResultCompile::from_content(vec![
                                rdocx_decl::paragraph::Paragraph {
                                    contents: vec![
                                        Equation {
                                            latex: ast.formula.clone(),
                                            equation_type: EquationType::Display,
                                        }
                                        .into(),
                                    ],
                                    style: style.rdocx_style,
                                }
                                .into(),
                            ])
                        })
                        .await
                }),
        )
        .await
    }
}
