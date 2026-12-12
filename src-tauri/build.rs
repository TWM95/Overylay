use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=certs/riotgames.pem");
    if !Path::new("certs/riotgames.pem").exists() {
        panic!(
            "\n\nMissing src-tauri/certs/riotgames.pem.\n\
             Run `npm run fetch-cert` once to download Riot's local root certificate.\n\
             The app pins this certificate so it only talks to the real League client.\n\n"
        );
    }
    // Only commands listed here can be called from the UI, and each window
    // must also be granted them in capabilities/*.json.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_league_status",
            "toggle_overlay",
            "set_overlay_move_mode",
            "get_overlay_move_mode",
            "reset_overlay_layout",
            "get_champ_runes",
            "get_item_build",
            "get_game_build",
            "get_owned_items",
            "get_client_images",
            "import_rune_page",
            "import_item_set",
            "get_match_history",
            "get_post_game",
            "dismiss_post_game",
            "get_tft_recipes",
            "get_tft_tiers",
            "get_tft_meta_comps",
            "get_tft_assets",
            "get_tft_item_reference",
            "get_mayhem_augments",
            "set_box_minimized",
            "get_box_minimized",
            "check_for_update",
            "install_update",
        ]),
    ))
    .expect("failed to run tauri-build");
}
