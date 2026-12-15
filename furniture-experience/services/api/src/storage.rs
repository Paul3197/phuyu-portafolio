//! Almacenamiento local de archivos subidos (PDF §7, §9).
//!
//! Los archivos viven en `UPLOAD_DIR`, fuera de cualquier directorio público; solo se
//! sirven a través de la API. El nombre lo genera el servidor (UUID aleatorio) y la
//! extensión sale de la firma real del archivo, nunca del nombre ni del `Content-Type`
//! que declare el cliente. Migrar a un S3 compatible implica reemplazar esta estructura.

use std::path::PathBuf;

use uuid::Uuid;

/// Tamaño máximo de una imagen de referencia.
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImageKind {
    Jpeg,
    Png,
    Webp,
}

impl ImageKind {
    /// Detecta el formato por la firma (magic bytes); `None` si no es una imagen permitida.
    pub fn sniff(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
            Some(Self::Png)
        } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Some(Self::Webp)
        } else {
            None
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }

    /// Formato según la extensión de una clave que generó `put_image`.
    pub fn from_key(key: &str) -> Option<Self> {
        match key.rsplit_once('.')?.1 {
            "jpg" => Some(Self::Jpeg),
            "png" => Some(Self::Png),
            "webp" => Some(Self::Webp),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct LocalStorage {
    dir: PathBuf,
}

impl LocalStorage {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Solo claves con la forma que genera `put_image`: impide recorrer directorios.
    fn path(&self, key: &str) -> Option<PathBuf> {
        let (stem, ext) = key.rsplit_once('.')?;
        let valid = stem.len() == 32
            && stem.bytes().all(|b| b.is_ascii_hexdigit())
            && matches!(ext, "jpg" | "png" | "webp");
        valid.then(|| self.dir.join(key))
    }

    /// Guarda la imagen con nombre aleatorio y devuelve su clave.
    pub async fn put_image(&self, kind: ImageKind, bytes: &[u8]) -> std::io::Result<String> {
        tokio::fs::create_dir_all(&self.dir).await?;
        let key = format!("{}.{}", Uuid::new_v4().simple(), kind.extension());
        let path = self.path(&key).expect("clave generada válida");
        tokio::fs::write(path, bytes).await?;
        Ok(key)
    }

    pub async fn get(&self, key: &str) -> Option<Vec<u8>> {
        tokio::fs::read(self.path(key)?).await.ok()
    }

    pub async fn delete(&self, key: &str) {
        if let Some(path) = self.path(key) {
            let _ = tokio::fs::remove_file(path).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_real_signatures_only() {
        assert_eq!(
            ImageKind::sniff(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(ImageKind::Jpeg)
        );
        assert_eq!(
            ImageKind::sniff(b"\x89PNG\r\n\x1a\n0000"),
            Some(ImageKind::Png)
        );
        assert_eq!(ImageKind::sniff(b"RIFF0000WEBPVP8 "), Some(ImageKind::Webp));
        assert_eq!(ImageKind::sniff(b"RIFF0000WAVEfmt "), None);
        assert_eq!(ImageKind::sniff(b"<svg xmlns='x'></svg>"), None);
        assert_eq!(ImageKind::sniff(b"MZ\x90\x00"), None);
        assert_eq!(ImageKind::sniff(b""), None);
    }

    #[test]
    fn rejects_keys_that_could_escape_the_directory() {
        let storage = LocalStorage::new(PathBuf::from("x"));
        assert!(storage.path("../secreto.png").is_none());
        assert!(storage.path("a/b.png").is_none());
        assert!(
            storage
                .path("0123456789abcdef0123456789abcdef.exe")
                .is_none()
        );
        assert!(
            storage
                .path("0123456789abcdef0123456789abcdef.png")
                .is_some()
        );
    }
}
