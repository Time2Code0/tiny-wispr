//! App icons as `data:` URLs for the frontend, looked up once per app id.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use base64::Engine;
use tw_core::groups::app_key;

/// Remembers each app's icon, or that it has none, by [`app_key`].
pub struct IconCache<F> {
    lookup: F,
    icons: Mutex<HashMap<String, Option<Arc<str>>>>,
}

impl<F: Fn(&str) -> Option<Vec<u8>>> IconCache<F> {
    pub fn new(lookup: F) -> Self {
        Self {
            lookup,
            icons: Mutex::new(HashMap::new()),
        }
    }

    pub fn get(&self, id: &str) -> Option<Arc<str>> {
        let key = app_key(id);
        if key.is_empty() {
            return None;
        }
        if let Some(cached) = self.icons.lock().ok()?.get(&key) {
            return cached.clone();
        }
        // Looked up without the lock held: reading a bundle can take a while.
        let url: Option<Arc<str>> = (self.lookup)(id.trim()).map(|png| {
            let data = base64::engine::general_purpose::STANDARD.encode(png);
            format!("data:image/png;base64,{data}").into()
        });
        if let Ok(mut icons) = self.icons.lock() {
            icons.insert(key, url.clone());
        }
        url
    }
}

type Lookup = fn(&str) -> Option<Vec<u8>>;

/// The icon of the app with this id, from the OS on first use.
pub fn app_icon(id: &str) -> Option<Arc<str>> {
    static CACHE: OnceLock<IconCache<Lookup>> = OnceLock::new();
    CACHE
        .get_or_init(|| IconCache::new(tw_os::icons::app_icon_png as Lookup))
        .get(id)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn looks_each_app_up_once() {
        let calls = AtomicUsize::new(0);
        let cache = IconCache::new(|id: &str| {
            calls.fetch_add(1, Ordering::SeqCst);
            (id == "com.example.app").then(|| vec![1, 2, 3])
        });
        let icon = cache.get("com.example.app");
        assert_eq!(icon.as_deref(), Some("data:image/png;base64,AQID"));
        assert_eq!(cache.get(" COM.EXAMPLE.APP "), icon);
        assert_eq!(cache.get("com.example.none"), None);
        assert_eq!(cache.get("com.example.none"), None);
        assert_eq!(cache.get(""), None);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }
}
