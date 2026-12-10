use std::sync::{Arc, RwLock};

use crate::{
    compiler::{
        BaseCompiler, BaseCompilerDataRef, Compile, Compiler, Ctx, ResultCompile, text::Text,
    },
    data, rdocx_decl,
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
    pub level: usize,
}

pub type Title = BaseCompiler<Style, Data>;

impl Compile<data::Title> for Title {
    async fn compile(
        &self,
        compiler: &Compiler,
        ast: &data::Title,
        ctx: &Ctx,
        cash: Arc<RwLock<super::Cash>>,
    ) -> Option<ResultCompile> {
        OptionFuture::from(
            BaseCompilerDataRef::new(&Data { level: ast.level }, ctx)
                .eq(&self.data)
                .then_some(async move {
                    self.style
                        .compile(ast, &self.data)
                        .await
                        .unwrap_or_else(|style: Style| async move {
                            ResultCompile::from_content(vec![
                                rdocx_decl::paragraph::Paragraph {
                                    contents: join_all(
                                        ast.text
                                            .iter()
                                            .cloned()
                                            .map(|text| {
                                                let cash = cash.clone();
                                                async move {
                                                    (Text).compile(compiler, &text, ctx, cash).await
                                                }
                                            })
                                            .collect_vec(),
                                    )
                                    .await,
                                    style: style.rdocx_style,
                                }
                                .into(),
                            ])
                        }).await
                }),
        )
        .await
    }
}
