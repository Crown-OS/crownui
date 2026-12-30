use crate::ClipboardData;

#[derive(Default)]
pub(super) struct Clipboard {
    #[cfg(not(target_os = "android"))]
    system: Option<arboard::Clipboard>,
    local: Option<String>,
}

pub(super) fn plain_text(mime: &str) -> bool {
    mime.split(';')
        .next()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("text/plain"))
}

impl Clipboard {
    #[cfg(not(target_os = "android"))]
    fn system(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.system.is_none() {
            self.system = arboard::Clipboard::new().ok();
        }
        self.system.as_mut()
    }

    pub fn set(&mut self, text: String) {
        #[cfg(not(target_os = "android"))]
        if let Some(system) = self.system() {
            let _ = system.set_text(text);
            return;
        }
        self.local = Some(text);
    }

    pub fn text(&mut self) -> Option<String> {
        #[cfg(not(target_os = "android"))]
        if let Some(system) = self.system() {
            return system.get_text().ok();
        }
        self.local.clone()
    }

    pub fn read(&mut self, mime_types: Vec<String>) -> Option<ClipboardData> {
        Some(ClipboardData {
            mime_type: mime_types.into_iter().find(|mime| plain_text(mime))?,
            data: self.text()?.into_bytes(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_plain_text() {
        assert!(plain_text("text/plain;charset=utf-8"));
        assert!(!plain_text("text/html"));
        assert!(!plain_text("text/plaintext"));
    }
}
