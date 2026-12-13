use lsp_types::{
    DidChangeTextDocumentParams, DidOpenTextDocumentParams, DidSaveTextDocumentParams,
};
use lsp_types::notification::{
    DidChangeTextDocument, DidOpenTextDocument, DidSaveTextDocument,
    Notification as LspNotification,
};

use lsp_server::{Connection, IoThreads, Notification};

use crate::{State, publish_hints};

pub(crate) fn match_notification(notif: Notification,
    connection: &Connection,
    state: &mut State)-> Result<(), Box<dyn std::error::Error>>{

    match notif.method.as_str() {

        DidOpenTextDocument::METHOD => {
            if let Ok(params) =
                notif.extract::<DidOpenTextDocumentParams>(DidOpenTextDocument::METHOD)
            {
                let uri = params.text_document.uri;
                let text = params.text_document.text;
                state.buffers.insert(uri.as_str().to_string(), text.clone());
                publish_hints(&connection, &state, uri, &text)?;
            }
        }
        DidChangeTextDocument::METHOD => {
            if let Ok(params) =
                notif.extract::<DidChangeTextDocumentParams>(DidChangeTextDocument::METHOD)
            {
                if let Some(change) = params.content_changes.into_iter().last() {
                    let uri = params.text_document.uri;
                    state
                        .buffers
                        .insert(uri.as_str().to_string(), change.text.clone());
                    publish_hints(&connection, &state, uri, &change.text)?;
                }
            }
        }
        DidSaveTextDocument::METHOD => {
            if let Ok(params) =
                notif.extract::<DidSaveTextDocumentParams>(DidSaveTextDocument::METHOD)
            {
                let uri = params.text_document.uri;
                if let Some(text) = state.buffers.get(uri.as_str()).cloned() {
                    publish_hints(&connection, &state, uri, &text)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}
