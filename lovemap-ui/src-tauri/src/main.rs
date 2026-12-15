#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kg_client::capture::{LinkSuggestion, MemoryPost};
use kg_client::runtime::{ClientHandle, ClientRuntime};
use kg_core::model::Pack;
use tauri::State;

struct AppState {
    client: ClientHandle,
}

#[tauri::command]
fn suggest_links(state: State<'_, AppState>, post_text: String, query: String) -> Vec<LinkSuggestion> {
    state.client.suggest_links(post_text, query)
}

#[tauri::command]
fn create_post(state: State<'_, AppState>, post: MemoryPost) -> Option<MemoryPost> {
    state.client.create_post(post)
}

#[tauri::command]
fn list_posts(state: State<'_, AppState>) -> Vec<MemoryPost> {
    state.client.list_posts()
}

fn main() {
    let runtime = ClientRuntime::start(Pack {
        id: "personal".to_string(),
        scope: None,
        nodes: Vec::new(),
        edges: Vec::new(),
    });

    tauri::Builder::default()
        .manage(AppState {
            client: runtime.handle.clone(),
        })
        .invoke_handler(tauri::generate_handler![suggest_links, create_post, list_posts])
        .run(tauri::generate_context!())
        .expect("error while running Love Map Tauri application");
}
