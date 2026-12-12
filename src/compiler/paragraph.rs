use std::sync::{Arc, RwLock};

use crate::{
    compiler::{
        BaseCompiler, BaseCompilerDataRef, Compile, Compiler, Ctx, ResultCompile, utils::text_compile,
    },
    data::{self, ParagraphType},
    rdocx_decl::{self},
};
use futures::future::{OptionFuture, join_all};
use itertools::Itertools;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Style {
    pub rdocx_style: rdocx_decl::paragraph::Style,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Data {
    pub paragraph_type: ParagraphType,
}

pub type Paragraph = BaseCompiler<Style, Data>;

impl Compile<data::Paragraph> for Paragraph {
    async fn compile(
        &self,
        compiler: &Compiler,
        ast: &data::Paragraph,
        ctx: &Ctx,
        local_ctx: &serde_json::Value,
        cash: Arc<RwLock<super::Cash>>,
    ) -> Option<ResultCompile> {
        OptionFuture::from(
            BaseCompilerDataRef::new(
                &Data {
                    paragraph_type: ast.paragraph_type.clone(),
                },
                ctx,
                local_ctx,
            )
            .eq(&self.data)
            .then_some(async move {
                self.style
                    .compile(compiler, ast, &self.data, cash.clone())
                    .await
                    .unwrap_or_else(|style: Style| async move {
                        ResultCompile::from_content(vec![
                            rdocx_decl::paragraph::Paragraph {
                                contents: join_all(
                                    ast.text
                                        .iter()
                                        .cloned()
                                        .map(|text| {
                                            async move {
                                                text_compile(&text).await
                                            }
                                        })
                                        .collect_vec(),
                                )
                                .await,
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
