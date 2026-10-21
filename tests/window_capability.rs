//! Başlıktaki `data-tauri-drag-region` ancak pencereye sürükleme izni
//! verilirse çalışır (Tauri 2 ACL). İzin dışında bir şey verilmemeli.

const CAPABILITY: &str = include_str!("../capabilities/default.json");

#[test]
fn main_window_may_start_dragging_and_nothing_else() {
    let cap: serde_json::Value = serde_json::from_str(CAPABILITY).unwrap();
    assert_eq!(cap["windows"], serde_json::json!(["main"]));
    assert_eq!(
        cap["permissions"],
        serde_json::json!(["core:window:allow-start-dragging"])
    );
}
