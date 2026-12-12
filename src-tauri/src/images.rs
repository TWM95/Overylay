//! Pictures from the League client (and Community Dragon for TFT), served to
//! the app's own windows through an app-only link: `clientimg://localhost/<path>`
//! (`http://clientimg.localhost/<path>` on Windows).
//!
//! Replies to the windows carry only these short links. Each picture is
//! downloaded once, kept in memory (up to a limit), and the window's browser
//! caches it, so the same icon used 50 times in match history is sent once.
//!
//! Only the client's own game-data images can be asked for (see
//! [`champ::is_allowed_asset`]), and only the app's windows can load these links.

use crate::{
    champ,
    league::{Credentials, Lcu},
};
use futures_util::{StreamExt, stream};
use std::{collections::HashMap, sync::Arc, sync::Mutex};
use tauri::http::{Request, Response, StatusCode, header};

/// The link scheme the windows load pictures from.
pub const SCHEME: &str = "clientimg";

/// Pictures kept in memory, at most this many bytes. Past that the cache starts over.
const MAX_CACHE_BYTES: usize = 48 * 1024 * 1024;
/// The largest picture accepted from Community Dragon.
const MAX_MIRROR_BYTES: usize = 512 * 1024;
/// How many pictures to download at once.
const PARALLEL: usize = 8;

#[derive(Clone)]
struct Image {
    mime: &'static str,
    bytes: Arc<[u8]>,
}

#[derive(Default)]
struct Cache {
    map: HashMap<String, Image>,
    bytes: usize,
}

pub struct ImageStore {
    /// For Community Dragon's copy of the game's pictures.
    mirror: reqwest::Client,
    cache: Mutex<Cache>,
}

/// What kind of picture the bytes are, or `None` if they aren't one we show.
pub fn mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"RIFF") {
        Some("image/webp")
    } else {
        None
    }
}

/// The link a window uses to show the picture at a client path.
pub fn url(path: &str) -> String {
    if cfg!(windows) {
        format!("http://{SCHEME}.localhost{path}")
    } else {
        format!("{SCHEME}://localhost{path}")
    }
}

/// `/lol-game-data/assets/ASSETS/Maps/TFT/Icons/X.png` →
/// `https://raw.communitydragon.org/latest/game/assets/maps/tft/icons/x.png`
pub fn mirror_url(client_path: &str) -> Option<String> {
    let rest = client_path.strip_prefix("/lol-game-data/assets/")?;
    let rest = rest.to_lowercase();
    if rest.is_empty()
        || rest.contains("..")
        || !rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c))
    {
        return None;
    }
    Some(format!(
        "https://raw.communitydragon.org/latest/game/{rest}"
    ))
}

/// Only the client's own game-data pictures. Links arrive still percent-encoded,
/// and `%2e%2e` would turn back into `..` on the way to the client, so any `%`
/// or backslash is refused outright (client asset paths never contain them).
fn allowed(path: &str) -> bool {
    !path.contains('%') && !path.contains('\\') && champ::is_allowed_asset(path)
}

impl ImageStore {
    pub fn new(mirror: reqwest::Client) -> Self {
        Self {
            mirror,
            cache: Mutex::default(),
        }
    }

    fn cached(&self, path: &str) -> Option<Image> {
        self.cache.lock().unwrap().map.get(path).cloned()
    }

    fn keep(&self, path: &str, image: &Image) {
        let mut cache = self.cache.lock().unwrap();
        if cache.bytes + image.bytes.len() > MAX_CACHE_BYTES {
            *cache = Cache::default();
        }
        cache.bytes += image.bytes.len();
        if let Some(old) = cache.map.insert(path.to_string(), image.clone()) {
            cache.bytes -= old.bytes.len();
        }
    }

    async fn download_mirror(&self, path: &str) -> Option<Image> {
        let resp = self.mirror.get(mirror_url(path)?).send().await.ok()?;
        if !resp.status().is_success()
            || resp
                .content_length()
                .is_some_and(|n| n as usize > MAX_MIRROR_BYTES)
        {
            return None;
        }
        let bytes = resp.bytes().await.ok()?;
        if bytes.len() > MAX_MIRROR_BYTES {
            return None;
        }
        Some(Image {
            mime: mime(&bytes)?,
            bytes: bytes.to_vec().into(),
        })
    }

    /// Downloads a picture if it isn't in memory yet: from the client, and if
    /// that fails and `mirror` is on, from Community Dragon.
    async fn load(&self, lcu: Option<&Lcu<'_>>, path: &str, mirror: bool) -> Option<Image> {
        if !allowed(path) {
            return None;
        }
        if let Some(image) = self.cached(path) {
            return Some(image);
        }
        let mut image = None;
        if let Some(lcu) = lcu
            && let Ok(bytes) = lcu.get_bytes(path).await
            && let Some(mime) = mime(&bytes)
        {
            image = Some(Image {
                mime,
                bytes: bytes.into(),
            });
        }
        if image.is_none() && mirror {
            image = self.download_mirror(path).await;
        }
        let image = image?;
        self.keep(path, &image);
        Some(image)
    }

    /// Links for many client paths, downloading a few at a time. A path whose
    /// picture can't be found maps to an empty string, so the UI shows a placeholder.
    pub async fn links(
        &self,
        lcu: Option<&Lcu<'_>>,
        paths: impl IntoIterator<Item = String>,
        mirror: bool,
    ) -> HashMap<String, String> {
        let mut unique: Vec<String> = paths.into_iter().collect();
        unique.sort();
        unique.dedup();
        stream::iter(unique)
            .map(|path| async move {
                let link = match self.load(lcu, &path, mirror).await {
                    Some(_) => url(&path),
                    None => String::new(),
                };
                (path, link)
            })
            .buffer_unordered(PARALLEL)
            .collect()
            .await
    }

    /// The link for one client picture, or empty if it can't be loaded.
    pub async fn link(&self, lcu: &Lcu<'_>, path: &str) -> String {
        match self.load(Some(lcu), path, false).await {
            Some(_) => url(path),
            None => String::new(),
        }
    }

    /// Swaps client paths for links in place (empty when there's no picture).
    pub async fn fill<'s>(&self, lcu: &Lcu<'_>, icons: impl IntoIterator<Item = &'s mut String>) {
        let icons: Vec<&mut String> = icons.into_iter().collect();
        let links = self
            .links(Some(lcu), icons.iter().map(|s| s.to_string()), false)
            .await;
        for icon in icons {
            *icon = links.get(icon.as_str()).cloned().unwrap_or_default();
        }
    }

    /// Answers a window asking for a picture link.
    pub async fn serve(
        &self,
        lcu_http: &reqwest::Client,
        creds: Option<Credentials>,
        request: &Request<Vec<u8>>,
    ) -> Response<Vec<u8>> {
        let path = request.uri().path();
        let lcu = creds.as_ref().map(|creds| Lcu {
            http: lcu_http,
            creds,
        });
        // Normally already in memory. If it was dropped, fetch it again.
        match self.load(lcu.as_ref(), path, true).await {
            Some(image) => Response::builder()
                .header(header::CONTENT_TYPE, image.mime)
                .header(header::CACHE_CONTROL, "max-age=86400")
                .body(image.bytes.to_vec()),
            None => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header(header::CACHE_CONTROL, "no-store")
                .body(Vec::new()),
        }
        .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_mirror_urls() {
        let path = "/lol-game-data/assets/ASSETS/Maps/TFT/Icons/X.png";
        assert!(url(path).ends_with("localhost/lol-game-data/assets/ASSETS/Maps/TFT/Icons/X.png"));
        assert_eq!(
            mirror_url(path).as_deref(),
            Some("https://raw.communitydragon.org/latest/game/assets/maps/tft/icons/x.png")
        );
        assert_eq!(mirror_url("/lol-game-data/assets/../x.png"), None);
        assert_eq!(mirror_url("/other/x.png"), None);
    }

    #[test]
    fn refuses_encoded_or_outside_paths() {
        assert!(allowed("/lol-game-data/assets/ASSETS/x.png"));
        assert!(!allowed(
            "/lol-game-data/assets/%2e%2e/%2e%2e/lol-summoner/v1/current-summoner"
        ));
        assert!(!allowed("/lol-game-data/assets/..\\x.png"));
        assert!(!allowed("/lol-game-data/assets\\x.png"));
        assert!(!allowed("/lol-summoner/v1/current-summoner"));
    }

    #[tokio::test]
    async fn serves_404_for_encoded_dot_dot() {
        let store = ImageStore::new(reqwest::Client::new());
        let lcu_http = crate::league::http_client().unwrap();
        let creds = Credentials {
            port: 1,
            password: "x".into(),
        };
        let request = Request::builder()
            .uri(url(
                "/lol-game-data/assets/%2e%2e/%2e%2e/lol-summoner/v1/current-summoner",
            ))
            .body(Vec::new())
            .unwrap();
        let response = store.serve(&lcu_http, Some(creds), &request).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn knows_picture_kinds() {
        assert_eq!(mime(b"\x89PNG...."), Some("image/png"));
        assert_eq!(mime(&[0xFF, 0xD8, 0]), Some("image/jpeg"));
        assert_eq!(mime(b"RIFF...."), Some("image/webp"));
        assert_eq!(mime(b"<html>"), None);
    }

    #[test]
    fn cache_starts_over_past_its_limit() {
        let store = ImageStore::new(reqwest::Client::new());
        let big = Image {
            mime: "image/png",
            bytes: vec![0u8; MAX_CACHE_BYTES / 2 + 1].into(),
        };
        store.keep("/a", &big);
        store.keep("/a", &big);
        assert_eq!(store.cache.lock().unwrap().map.len(), 1);
        store.keep("/b", &big);
        let cache = store.cache.lock().unwrap();
        assert!(cache.map.contains_key("/b") && !cache.map.contains_key("/a"));
        assert_eq!(cache.bytes, big.bytes.len());
    }

    /// Downloads a real icon from Community Dragon (no League client needed).
    #[tokio::test]
    #[ignore = "uses the network"]
    async fn serves_a_mirror_picture() {
        let store = ImageStore::new(crate::tft_assets::cdragon_client().unwrap());
        let lcu_http = crate::league::http_client().unwrap();
        let path = "/lol-game-data/assets/ASSETS/Maps/TFT/Icons/Items/Hexcore/TFT_Item_BFSword.png";
        let request = Request::builder().uri(url(path)).body(Vec::new()).unwrap();
        let response = store.serve(&lcu_http, None, &request).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/png");
        assert!(store.cached(path).is_some());

        let request = Request::builder()
            .uri(url("/not-allowed.png"))
            .body(Vec::new())
            .unwrap();
        let response = store.serve(&lcu_http, None, &request).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
