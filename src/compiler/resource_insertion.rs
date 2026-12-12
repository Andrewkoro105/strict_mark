use std::sync::{Arc, RwLock};

use crate::{
    compiler::{BaseCompiler, BaseCompilerDataRef, Compile, Compiler, Ctx, ResultCompile, utils::text_compile},
    data,
    rdocx_decl::{
        self,
        run::{self, PictureId, Run},
    },
};
use futures::future::{OptionFuture, join_all};
use itertools::Itertools;
use serde::{Deserialize, Serialize};
use sugar::hashmap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Style {
    pub rdocx_style_for_image: rdocx_decl::paragraph::Style,
    pub rdocx_style_for_caption: rdocx_decl::paragraph::Style,
    pub dpi: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Data;

pub type ResourceInsertion = BaseCompiler<Style, Data>;

impl Compile<data::ResourceInsertion> for ResourceInsertion {
    async fn compile(
        &self,
        compiler: &Compiler,
        ast: &data::ResourceInsertion,
        ctx: &Ctx,
        local_ctx: &serde_json::Value,
        cash: Arc<RwLock<super::Cash>>,
    ) -> Option<ResultCompile> {
        OptionFuture::from(
            BaseCompilerDataRef::new(&Data, ctx, local_ctx)
                .eq(&self.data)
                .then_some(async move {
                    self.style
                        .compile(compiler, ast, &self.data, cash.clone())
                        .await
                        .unwrap_or_else(|style: Style| async move {
                            let id = PictureId::unique();
                            ResultCompile::from_content(vec![
                                rdocx_decl::paragraph::Paragraph {
                                    contents: vec![
                                        Run {
                                            contents: vec![run::Content::Picture {
                                                id: id.clone(),
                                                dpi: style.dpi,
                                            }],
                                            style: Default::default(),
                                        }
                                        .into(),
                                    ],
                                    style: style.rdocx_style_for_image,
                                }
                                .into(),
                                rdocx_decl::paragraph::Paragraph {
                                    contents: join_all(
                                        ast.caption
                                            .iter()
                                            .map(|text| async move { text_compile(text).await })
                                            .collect_vec(),
                                    )
                                    .await,
                                    style: style.rdocx_style_for_caption,
                                }
                                .into(),
                            ])
                            .concat(ResultCompile::from_style(Some(
                                rdocx_decl::document::Style {
                                    pictures: hashmap! {
                                        id => ast.path.clone(),
                                    },
                                    ..Default::default()
                                },
                            )))
                        })
                        .await
                }),
        )
        .await
    }
}
