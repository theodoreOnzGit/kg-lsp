use lsp_types::request::{CodeActionRequest, ExecuteCommand, GotoDefinition, HoverRequest, Request as _, SemanticTokensFullRequest};
use lsp_types::{
    DidChangeTextDocumentParams, SemanticTokensParams,
};
use lsp_types::notification::{
    DidChangeTextDocument, DidOpenTextDocument, DidSaveTextDocument,
    Notification as LspNotification,
};
use lsp_types::{
    CodeActionParams, DidOpenTextDocumentParams, DidSaveTextDocumentParams,
    ExecuteCommandParams, HoverParams,
    GotoDefinitionParams, 
};

use lsp_server::{Connection, IoThreads, Message, Notification, Request, Response};

use crate::hover::handle_hover;
use crate::{State, code_actions, definitions, publish_hints, semantic_tokens};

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


pub(crate) fn match_request(req: Request,
    connection: &Connection,
    state: &mut State)-> Result<(), Box<dyn std::error::Error>>{
    match req.method.as_str() {
        HoverRequest::METHOD => {
            if let Ok((id, params)) = req.extract::<HoverParams>(HoverRequest::METHOD) {
                let hover = handle_hover(state, &params);
                let resp = Response::new_ok(id, hover);
                connection.sender.send(Message::Response(resp))?;
            }
        }
        CodeActionRequest::METHOD => {
            if let Ok((id, params)) =
                req.extract::<CodeActionParams>(CodeActionRequest::METHOD)
            {
                let actions = code_actions::handle_code_action(state, &params);
                let resp = Response::new_ok(id, actions);
                connection.sender.send(Message::Response(resp))?;
            }
        }
        ExecuteCommand::METHOD => {
            if let Ok((id, params)) =
                req.extract::<ExecuteCommandParams>(ExecuteCommand::METHOD)
            {
                if let Err(err) =
                    code_actions::handle_execute_command(&connection, state, &params)
                {
                    eprintln!("[kg-lsp] executeCommand failed: {err}");
                }
                let resp = Response::new_ok(id, serde_json::Value::Null);
                connection.sender.send(Message::Response(resp))?;
            }
        },
        GotoDefinition::METHOD => {
            if let Ok((id, params)) =
                req.extract::<GotoDefinitionParams>(GotoDefinition::METHOD)
            {
                let def = definitions::handle_definition(&state, &params);
                let resp = Response::new_ok(id, def);
                connection.sender.send(Message::Response(resp))?;
            }
        },
        SemanticTokensFullRequest::METHOD => {
            if let Ok((id, params)) =
                req.extract::<SemanticTokensParams>(SemanticTokensFullRequest::METHOD)
            {
                let result = semantic_tokens::handle_semantic_tokens_full(state, &params);
                let resp = Response::new_ok(id, result);
                connection.sender.send(Message::Response(resp))?;
            }
        }
        _ => {
            let resp = Response::new_ok(req.id, serde_json::Value::Null);
            connection.sender.send(Message::Response(resp))?;
        }


    }
    Ok(())
}
