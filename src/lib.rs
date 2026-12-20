pub mod music;
pub mod parser;

#[cfg(feature = "server")]
pub mod db;

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

/// WebAssembly entrypoint: parse Western/Sargam score into JSON (`ParsedScore`).
#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn parse_score_json(input: &str, default_octave: i32, sargam_root_midi: u8) -> String {
    let parsed = parser::parse_score(input, default_octave, sargam_root_midi);
    serde_json::to_string(&parsed).unwrap_or_else(|_| {
        "{\"events\":[],\"total_beats\":0,\"unknown\":[]}".to_string()
    })
}

/// WebAssembly entrypoint: return the curated open-source instrument catalog as JSON.
#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn list_instruments_json() -> String {
    let list = music::instruments();
    serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
}
