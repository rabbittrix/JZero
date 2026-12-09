//! LSP backend state and tower-lsp handler (Phase 6).

use crate::analysis::check_source;
use crate::diagnostics::diagnostics_for_source;
use crate::features::{completion_items, document_symbols, hover_at};
use dashmap::DashMap;
use thiserror::Error;
use tower_lsp::jsonrpc::Result as RpcResult;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer};
use tracing::instrument;

#[derive(Debug, Error)]
pub enum LspError {
    #[error("parse failed: {0}")]
    Parse(String),
    #[error("type check failed: {0}")]
    TypeCheck(String),
}

pub struct JzeroLanguageServer {
    client: Client,
    documents: DashMap<Url, String>,
}

impl JzeroLanguageServer {
    pub fn new(client: Client) -> Self {
        Self {
            client,
            documents: DashMap::new(),
        }
    }

    async fn publish_for_uri(&self, uri: Url, source: &str) {
        let diags = diagnostics_for_source(source);
        let _ = self.client.publish_diagnostics(uri, diags, None).await;
    }

    fn source_at(&self, uri: &Url) -> Option<String> {
        self.documents.get(uri).map(|e| e.clone())
    }

    fn offset_from_position(source: &str, pos: Position) -> usize {
        let mut off = 0usize;
        for (i, line_text) in source.split('\n').enumerate() {
            if i as u32 == pos.line {
                return off + (pos.character as usize).min(line_text.len());
            }
            off += line_text.len() + 1;
        }
        source.len()
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for JzeroLanguageServer {
    #[instrument(skip(self, params))]
    async fn initialize(&self, params: InitializeParams) -> RpcResult<InitializeResult> {
        tracing::info!(
            root = ?params.root_uri,
            "JZero compiler LSP initializing"
        );
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                completion_provider: Some(CompletionOptions {
                    trigger_characters: Some(vec!["@".into(), ".".into()]),
                    ..CompletionOptions::default()
                }),
                document_symbol_provider: Some(OneOf::Left(true)),
                ..Default::default()
            },
            server_info: Some(ServerInfo {
                name: super::server_name().to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
            ..Default::default()
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        let _ = self
            .client
            .log_message(MessageType::INFO, "JZero compiler LSP ready")
            .await;
    }

    async fn shutdown(&self) -> RpcResult<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        let text = params.text_document.text;
        self.publish_for_uri(uri.clone(), &text).await;
        self.documents.insert(uri, text);
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        if let Some(change) = params.content_changes.into_iter().last() {
            let text = change.text;
            self.publish_for_uri(uri.clone(), &text).await;
            self.documents.insert(uri, text);
        }
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let uri = params.text_document.uri;
        self.documents.remove(&uri);
        let _ = self.client.publish_diagnostics(uri, vec![], None).await;
    }

    async fn did_save(&self, params: DidSaveTextDocumentParams) {
        if let Some(text) = params.text {
            let uri = params.text_document.uri;
            self.publish_for_uri(uri.clone(), &text).await;
            self.documents.insert(uri, text);
        }
    }

    async fn hover(&self, params: HoverParams) -> RpcResult<Option<Hover>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let Some(source) = self.source_at(&uri) else {
            return Ok(None);
        };
        let offset = Self::offset_from_position(&source, pos);
        Ok(hover_at(&source, offset).map(|contents| Hover {
            contents: HoverContents::Markup(contents),
            range: None,
        }))
    }

    async fn completion(&self, params: CompletionParams) -> RpcResult<Option<CompletionResponse>> {
        let uri = params.text_document_position.text_document.uri;
        let pos = params.text_document_position.position;
        let Some(source) = self.source_at(&uri) else {
            return Ok(None);
        };
        let line = source
            .lines()
            .nth(pos.line as usize)
            .unwrap_or("");
        let items = completion_items(line, pos.character as usize);
        Ok(Some(CompletionResponse::Array(items)))
    }

    async fn document_symbol(
        &self,
        params: DocumentSymbolParams,
    ) -> RpcResult<Option<DocumentSymbolResponse>> {
        let uri = params.text_document.uri;
        let Some(source) = self.source_at(&uri) else {
            return Ok(None);
        };
        let symbols = document_symbols(&source);
        Ok(Some(DocumentSymbolResponse::Nested(symbols)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_phase1_demo() {
        let src = include_str!("../../../examples/phase1-demo/Phase1Demo.java");
        check_source(src).expect("phase1 demo");
    }
}