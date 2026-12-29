//! Vigila páginas de hilos y descarga los archivos nuevos que aparezcan.
use serde::{Deserialize, Serialize};
use crate::job::Request;
use crate::manager::{config_path, Manager};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};
use url::Url;

pub const MIN_MINUTES: u64 = 5;
pub const MAX_PER_CHECK: usize = 200;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Watch {
    pub url: String,
    pub name: String,
    pub minutes: u64,
    /// Lo que ya estaba al empezar no se descarga.
    pub only_new: bool,
    pub active: bool,
    pub seen: BTreeSet<String>,
    pub checked: bool,
    pub missing: u8,
    pub message: String,
}

/// Enlaces a archivos que aparecen en el HTML, en orden y sin repetir.
pub fn media_links(html: &str, base: &Url) -> Vec<String> {
    let bytes = html.as_bytes();
    let lower = html.to_ascii_lowercase();
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut seen = BTreeSet::new();
    for attribute in ["href", "src"] {
        for (at, _) in lower.match_indices(attribute) {
            if at == 0 || !bytes[at - 1].is_ascii_whitespace() {
                continue;
            }
            let Some(rest) = html[at + attribute.len()..].trim_start().strip_prefix('=') else { continue };
            let rest = rest.trim_start();
            let value = match rest.chars().next() {
                Some(q @ ('"' | '\'')) => rest[1..].split(q).next(),
                _ => rest.split(|c: char| c.is_whitespace() || c == '>').next(),
            };
            let value = value.unwrap_or("").replace("&amp;", "&").replace("&#38;", "&");
            let Ok(mut url) = base.join(value.trim()) else { continue };
            url.set_fragment(None);
            if matches!(url.scheme(), "http" | "https") && url.as_str().len() < 2000 && crate::batch::is_file(url.as_str()) {
                found.push((at, url.into()));
            }
        }
    }
    found.sort();
    found.into_iter().map(|(_, u)| u).filter(|u| seen.insert(u.clone())).collect()
}

impl Watch {
    /// Anota lo visto y devuelve lo que hay que descargar ahora.
    pub fn take_new(&mut self, links: Vec<String>) -> Vec<String> {
        self.missing = 0;
        if !self.checked && self.only_new {
            self.checked = true;
            self.seen.extend(links);
            return Vec::new();
        }
        self.checked = true;
        let mut out = Vec::new();
        for link in links {
            if out.len() == MAX_PER_CHECK {
                break;
            }
            if self.seen.insert(link.clone()) {
                out.push(link);
            }
        }
        out
    }
    /// Un 404 seguido tres veces significa que el hilo ya no existe.
    pub fn not_found(&mut self) {
        self.missing = self.missing.saturating_add(1);
        if self.missing >= 3 {
            self.active = false;
            self.message = "El hilo ya no existe; dejé de vigilarlo".into();
        }
    }
}

fn path() -> std::path::PathBuf {
    config_path().with_file_name("hilos.json")
}

pub fn load() -> Vec<Watch> {
    std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save(list: &[Watch]) {
    let target = path();
    if let Some(dir) = target.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let temporary = target.with_extension("tmp");
    if crate::history::write_private(&temporary, &serde_json::to_vec(list).unwrap_or_default()) {
        let _ = std::fs::rename(temporary, target);
    }
}

impl Manager {
    pub fn add_watch(&self, url: &str, name: &str, minutes: u64, only_new: bool) -> Result<(), String> {
        let parsed = Url::parse(url.trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https")).ok_or("Pega la dirección del hilo (http o https)")?;
        let name = match name.trim() {
            "" => parsed.path_segments().and_then(|s| s.rev().find(|p| !p.is_empty())).or(parsed.host_str()).unwrap_or("hilo").to_string(),
            n => n.to_string(),
        };
        let mut list = self.watches.lock().unwrap();
        if list.iter().any(|w| w.url == parsed.as_str()) {
            return Err("Ese hilo ya está en la lista".into());
        }
        list.push(Watch { url: parsed.into(), name, minutes: minutes.clamp(MIN_MINUTES, 24 * 60), only_new, active: true, ..Default::default() });
        save(&list);
        Ok(())
    }

    pub fn remove_watch(&self, url: &str) {
        let mut list = self.watches.lock().unwrap();
        list.retain(|w| w.url != url);
        save(&list);
    }

    pub fn set_watch_active(&self, url: &str, active: bool) {
        let mut list = self.watches.lock().unwrap();
        if let Some(w) = list.iter_mut().find(|w| w.url == url) {
            w.active = active;
            w.missing = 0;
        }
        save(&list);
    }
}

/// Lee el hilo una vez y encola lo nuevo.
pub fn check(manager: &Arc<Manager>, url: &str) {
    let result = crate::http::page(&Request { url: url.to_string(), ..Default::default() });
    let (links, folder) = {
        let mut list = manager.watches.lock().unwrap();
        let Some(w) = list.iter_mut().find(|w| w.url == url) else { return };
        let now = chrono::Local::now().format("%d/%m %H:%M");
        let links = match result {
            Ok(Some((html, base))) => {
                let new = w.take_new(media_links(&html, &base));
                w.message = format!("{now}: {} nuevos, {} vistos", new.len(), w.seen.len());
                new
            }
            Ok(None) => {
                w.message = format!("{now}: la página no existe");
                w.not_found();
                Vec::new()
            }
            Err(e) => {
                w.message = format!("{now}: {e}");
                Vec::new()
            }
        };
        let folder = format!("Hilo {}", w.name);
        save(&list);
        (links, folder)
    };
    for link in links {
        // Lo que aparece en un foro no es de confianza: solo direcciones públicas y sin cookies.
        let _ = manager.add(Request { kind: "direct".into(), url: link, referer: url.to_string(), folder: folder.clone(), public_only: true, ..Default::default() });
    }
}

/// Revisa cada hilo cuando le toca.
pub fn start(manager: Arc<Manager>) {
    std::thread::spawn(move || {
        let mut last: HashMap<String, Instant> = HashMap::new();
        loop {
            std::thread::sleep(Duration::from_secs(3));
            let due: Vec<String> = manager
                .watches
                .lock()
                .unwrap()
                .iter()
                .filter(|w| w.active && last.get(&w.url).is_none_or(|t| t.elapsed() >= Duration::from_secs(w.minutes.max(MIN_MINUTES) * 60)))
                .map(|w| w.url.clone())
                .collect();
            for url in due {
                check(&manager, &url);
                last.insert(url, Instant::now());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &str = r##"<a class="f" href="//i.4cdn.org/g/1.jpg">1.jpg</a><img src="//i.4cdn.org/g/1.jpg">
      <a href='/archivos/dos.webm?a=1&amp;b=2'>x</a><video><source src="clip.mp4"></video>
      <a href="otro.html">no</a><a href="javascript:alert(1).jpg">no</a><a href="#x.png">no</a>
      <a href=https://otro.example/tres.PDF>sin comillas</a><a data-href="falso.jpg">no</a>"##;

    #[test]
    fn saca_solo_enlaces_a_archivos() {
        let base = Url::parse("https://boards.example/g/thread/5").unwrap();
        assert_eq!(media_links(HTML, &base), [
            "https://i.4cdn.org/g/1.jpg",
            "https://boards.example/archivos/dos.webm?a=1&b=2",
            "https://boards.example/g/thread/clip.mp4",
            "https://otro.example/tres.PDF",
        ]);
    }

    #[test]
    fn cada_enlace_una_vez_y_solo_lo_nuevo_si_se_pide() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut all = Watch { active: true, ..Default::default() };
        assert_eq!(all.take_new(v(&["a", "b"])), v(&["a", "b"]));
        assert_eq!(all.take_new(v(&["a", "b", "c"])), v(&["c"]));
        let mut new = Watch { active: true, only_new: true, ..Default::default() };
        assert!(new.take_new(v(&["a", "b"])).is_empty());
        assert_eq!(new.take_new(v(&["b", "c"])), v(&["c"]));
    }

    #[test]
    fn limite_por_revision_sin_perder_los_demas() {
        let links: Vec<String> = (0..MAX_PER_CHECK + 5).map(|i| format!("{i:04}")).collect();
        let mut w = Watch::default();
        assert_eq!(w.take_new(links.clone()).len(), MAX_PER_CHECK);
        assert_eq!(w.take_new(links).len(), 5);
    }

    #[test]
    fn tres_404_detienen() {
        let mut w = Watch { active: true, ..Default::default() };
        w.not_found();
        w.not_found();
        assert!(w.active);
        w.not_found();
        assert!(!w.active);
    }

    #[test]
    fn una_revision_encola_en_su_carpeta_y_solo_direcciones_publicas() {
        crate::test_env();
        let page = br#"<a href="/uno.jpg">1</a><a href="/dos.pdf">2</a>"#.to_vec();
        let url = crate::http::tests::serve(std::sync::Arc::new(std::sync::Mutex::new((page, "\"p\""))));
        let m = crate::manager::Manager::new();
        *m.start_at.lock().unwrap() = Some(chrono::Local::now() + chrono::Duration::hours(1));
        m.add_watch(&url, "mi hilo", 1, false).unwrap();
        assert_eq!(m.watches.lock().unwrap().iter().find(|w| w.url == url).unwrap().minutes, MIN_MINUTES);
        check(&m, &url);
        check(&m, &url);
        let jobs = m.jobs.lock().unwrap().clone();
        let mine: Vec<_> = jobs.iter().filter(|j| j.req.referer == url).collect();
        assert_eq!(mine.len(), 2);
        assert!(mine.iter().all(|j| j.req.public_only && j.req.folder == "Hilo mi hilo" && j.req.cookies.is_empty()));
        assert!(m.add_watch("file:///etc/passwd", "", 5, false).is_err());
        m.remove_watch(&url);
    }
}
