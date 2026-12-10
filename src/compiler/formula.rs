use std::sync::{Arc, RwLock};

use crate::{
    compiler::{BaseCompiler, Compile, Compiler, Ctx, ResultCompile},
    data,
    rdocx_decl::{
        self,
        equation::{Equation, EquationType},
    },
};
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
        _compiler: &Compiler,
        ast: &data::Formula,
        _ctx: &Ctx,
        _cash: Arc<RwLock<super::Cash>>,
    ) -> Option<ResultCompile> {
        Some(
            self.style
                .compile(ast, &self.data)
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
                .await,
        )
    }
}
