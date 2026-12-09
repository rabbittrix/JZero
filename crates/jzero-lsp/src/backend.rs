//! LSP backend state and tower-lsp handler (Phase 6 stub).

use dashmap::DashMap;
use jzero_parser::parse_source;
use jzero_types::type_check;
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

    fn check_source(&self, source: &str) -> Result<(), LspError> {
        let unit = parse_source(source).map_err(|e| LspError::Parse(e.to_string()))?;
        type_check(unit).map_err(|e| LspError::TypeCheck(e.to_string()))?;
        Ok(())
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
        if let Err(e) = self.check_source(&text) {
            let _ = self
                .client
                .log_message(MessageType::WARNING, format!("{e}"))
                .await;
        }
        self.documents.insert(uri, text);
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        if let Some(change) = params.content_changes.into_iter().last() {
            let text = change.text;
            if let Err(e) = self.check_source(&text) {
                let _ = self
                    .client
                    .publish_diagnostics(
                        uri.clone(),
                        vec![Diagnostic {
                            message: e.to_string(),
                            severity: Some(DiagnosticSeverity::ERROR),
                            ..Diagnostic::default()
                        }],
                        None,
                    )
                    .await;
            } else {
                let _ = self.client.publish_diagnostics(uri.clone(), vec![], None).await;
            }
            self.documents.insert(uri, text);
        }
    }
}