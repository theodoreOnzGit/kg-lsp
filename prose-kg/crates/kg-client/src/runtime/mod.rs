use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use kg_core::matcher::SymbolTable;
use kg_core::model::Pack;
use kg_core::validate::{ValidationError, validate_pack};

use crate::capture::{LinkSuggestion, MemoryPost, suggest_links};

/// Requests sent from the Client Worker thread to the dedicated LSP Backend thread.
enum BackendRequest {
    SuggestLinks {
        post_text: String,
        query: String,
        reply: Sender<Vec<LinkSuggestion>>,
    },
    Validate {
        reply: Sender<Vec<ValidationError>>,
    },
    Shutdown,
}

/// Commands sent from the UI thread (Tauri / egui) to the Client Worker thread.
pub enum ClientCommand {
    SuggestLinks {
        post_text: String,
        query: String,
        reply: Sender<Vec<LinkSuggestion>>,
    },
    CreatePost {
        post: MemoryPost,
        reply: Sender<MemoryPost>,
    },
    ListPosts {
        reply: Sender<Vec<MemoryPost>>,
    },
    Validate {
        reply: Sender<Vec<ValidationError>>,
    },
    Shutdown,
}

/// UI-thread handle to the 3-thread hexagonal runtime (ADR-17).
/// Swappable across Tauri, egui, or CLI/tests.
#[derive(Clone)]
pub struct ClientHandle {
    tx: Sender<ClientCommand>,
}

impl ClientHandle {
    pub fn suggest_links(&self, post_text: String, query: String) -> Vec<LinkSuggestion> {
        let (reply, rx) = mpsc::channel();
        if self
            .tx
            .send(ClientCommand::SuggestLinks {
                post_text,
                query,
                reply,
            })
            .is_err()
        {
            return Vec::new();
        }
        rx.recv().unwrap_or_default()
    }

    pub fn create_post(&self, post: MemoryPost) -> Option<MemoryPost> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(ClientCommand::CreatePost { post, reply })
            .ok()?;
        rx.recv().ok()
    }

    pub fn list_posts(&self) -> Vec<MemoryPost> {
        let (reply, rx) = mpsc::channel();
        if self.tx.send(ClientCommand::ListPosts { reply }).is_err() {
            return Vec::new();
        }
        rx.recv().unwrap_or_default()
    }

    pub fn validate(&self) -> Vec<ValidationError> {
        let (reply, rx) = mpsc::channel();
        if self.tx.send(ClientCommand::Validate { reply }).is_err() {
            return Vec::new();
        }
        rx.recv().unwrap_or_default()
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(ClientCommand::Shutdown);
    }
}

pub struct ClientRuntime {
    pub handle: ClientHandle,
    backend_thread: Option<JoinHandle<()>>,
    worker_thread: Option<JoinHandle<()>>,
}

impl ClientRuntime {
    /// Spawns the 3-thread hexagonal runtime:
    /// 1. `kg-lsp-backend` thread (owns Pack + SymbolTable + validation)
    /// 2. `kg-client-worker` thread (owns feed/data state & calls backend)
    /// 3. Caller's UI thread (interacts via `ClientHandle`)
    pub fn start(pack: Pack) -> Self {
        let (backend_tx, backend_rx) = mpsc::channel::<BackendRequest>();
        let (worker_tx, worker_rx) = mpsc::channel::<ClientCommand>();

        let backend_thread = thread::Builder::new()
            .name("kg-lsp-backend".to_string())
            .spawn(move || run_backend_loop(pack, backend_rx))
            .expect("failed to spawn kg-lsp-backend thread");

        let worker_thread = thread::Builder::new()
            .name("kg-client-worker".to_string())
            .spawn(move || run_worker_loop(worker_rx, backend_tx))
            .expect("failed to spawn kg-client-worker thread");

        Self {
            handle: ClientHandle { tx: worker_tx },
            backend_thread: Some(backend_thread),
            worker_thread: Some(worker_thread),
        }
    }
}

impl Drop for ClientRuntime {
    fn drop(&mut self) {
        self.handle.shutdown();
        if let Some(h) = self.worker_thread.take() {
            let _ = h.join();
        }
        if let Some(h) = self.backend_thread.take() {
            let _ = h.join();
        }
    }
}

fn run_backend_loop(pack: Pack, rx: Receiver<BackendRequest>) {
    let symbols = SymbolTable::build(&pack);
    while let Ok(req) = rx.recv() {
        match req {
            BackendRequest::SuggestLinks {
                post_text,
                query,
                reply,
            } => {
                let hits = suggest_links(&pack, &symbols, &post_text, &query);
                let _ = reply.send(hits);
            }
            BackendRequest::Validate { reply } => {
                let errs = validate_pack(&pack);
                let _ = reply.send(errs);
            }
            BackendRequest::Shutdown => break,
        }
    }
}

fn run_worker_loop(rx: Receiver<ClientCommand>, backend: Sender<BackendRequest>) {
    let mut posts: Vec<MemoryPost> = Vec::new();
    while let Ok(cmd) = rx.recv() {
        match cmd {
            ClientCommand::SuggestLinks {
                post_text,
                query,
                reply,
            } => {
                let _ = backend.send(BackendRequest::SuggestLinks {
                    post_text,
                    query,
                    reply,
                });
            }
            ClientCommand::CreatePost { post, reply } => {
                posts.insert(0, post.clone());
                let _ = reply.send(post);
            }
            ClientCommand::ListPosts { reply } => {
                let _ = reply.send(posts.clone());
            }
            ClientCommand::Validate { reply } => {
                let _ = backend.send(BackendRequest::Validate { reply });
            }
            ClientCommand::Shutdown => {
                let _ = backend.send(BackendRequest::Shutdown);
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use kg_core::model::Node;

    use super::*;
    use crate::capture::Visibility;

    #[test]
    fn three_thread_runtime_suggests_and_stores_posts() {
        let pack = Pack {
            id: "test".to_string(),
            scope: None,
            nodes: vec![Node {
                id: "love:kovan".to_string(),
                title: "Kovan".to_string(),
                aliases: vec![],
                summary: "First dinner".to_string(),
            }],
            edges: Vec::new(),
        };

        let rt = ClientRuntime::start(pack);
        let hits = rt
            .handle
            .suggest_links("Dinner at Kovan".to_string(), String::new());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].node_id, "love:kovan");

        let created = rt
            .handle
            .create_post(MemoryPost {
                id: "post-1".to_string(),
                text: "Dinner at Kovan".to_string(),
                media: Vec::new(),
                date_label: Some("Nov 2024".to_string()),
                place_label: Some("Kovan".to_string()),
                visibility: Visibility::Private,
                linked_nodes: vec!["love:kovan".to_string()],
            })
            .expect("post should be created");
        assert_eq!(created.id, "post-1");
        assert_eq!(rt.handle.list_posts().len(), 1);
    }
}
