use std::sync::{Arc, RwLock};

use crate::{
    compiler::{BaseCompiler, BaseCompilerDataRef, Compile, Compiler, Ctx, ResultCompile},
    data::{self, EnumerateType},
    rdocx_decl::{
        self,
        list_level::ListLevel,
        paragraph::{ParagraphListLevel, ParagraphListLevelStyle},
    },
};
use futures::{
    StreamExt,
    future::{OptionFuture},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Style {
    pub rdocx_style: Vec<ListLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Data {
    enumerate_type: EnumerateType,
}

pub type Enumerate = BaseCompiler<Style, Data>;

impl Compile<data::Enumerate<data::ParseData>> for Enumerate {
    async fn compile(
        &self,
        compiler: &Compiler,
        ast: &data::Enumerate<data::ParseData>,
        ctx: &Ctx,
        local_ctx: &serde_json::Value,
        cash: Arc<RwLock<super::Cash>>,
    ) -> Option<ResultCompile> {
        OptionFuture::from(
            BaseCompilerDataRef::new(
                &Data {
                    enumerate_type: ast.enumerate_type.clone(),
                },
                ctx,
                local_ctx,
            )
            .eq(&self.data)
            .then_some(async move {
                self
                    .style
                    .compile(compiler, ast, &self.data, cash.clone())
                    .await
                    .unwrap_or_else(|style: Style| async move {
                        let paragraph_list_level_style =
                            ParagraphListLevelStyle::unique(style.rdocx_style);
                        futures::stream::iter(ast.data
                            .iter())
                            .fold(
                                ResultCompile::empty(),
                                |result_acc: ResultCompile, ast: &data::ParseData| {
                                    let cash = cash.clone();
                                    let paragraph_list_level_style = paragraph_list_level_style.clone();
                                    async move {
                                        let mut result =    
                                        <Compiler as Compile<data::ParseData, ResultCompile>>::compile(
                                            compiler, compiler, ast, ctx, local_ctx, cash,
                                        ).await;
                                        result.content.iter_mut().enumerate().for_each(|(i, content)| {
                                            match content {
                                                rdocx_decl::document::Content::Paragraph(paragraph) => {
                                                    let paragraph: &mut rdocx_decl::paragraph::Paragraph =
                                                        paragraph;
                                                    if let Some(list_level) =
                                                        paragraph.style.list_level.as_mut()
                                                    {
                                                        list_level.level += 1;
                                                    } else if i == 0 {
                                                        paragraph.style.list_level =
                                                            Some(ParagraphListLevel {
                                                                style: paragraph_list_level_style.clone(),
                                                                level: 1,
                                                            })
                                                    }
                                                }
                                            }
                                        });
                                        result_acc.concat(result)
                                    }
                                },
                            ).await
                    }).await
            }),
        )
        .await
    }
}
