use std::fmt;

const DEFAULT_PORT: u16 = 3000;
const DEFAULT_UPLOAD_DIR: &str = "storage/uploads";

pub struct Config {
    pub database_url: String,
    pub port: u16,
    /// Atributo `Secure` de la cookie de sesión. Activo salvo `COOKIE_SECURE=false`
    /// (solo para probar por HTTP fuera de localhost).
    pub cookie_secure: bool,
    /// Carpeta de archivos subidos (fuera del directorio público).
    pub upload_dir: std::path::PathBuf,
}

// Implementado a mano para que la URL (lleva la clave) nunca llegue a los logs.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &"[oculto]")
            .field("port", &self.port)
            .field("cookie_secure", &self.cookie_secure)
            .field("upload_dir", &self.upload_dir)
            .finish()
    }
}

#[derive(Debug, PartialEq)]
pub enum ConfigError {
    MissingDatabaseUrl,
    InvalidPort,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MissingDatabaseUrl => "falta DATABASE_URL (ver .env.example)",
            Self::InvalidPort => "API_PORT debe ser un puerto entre 1 y 65535",
        })
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let database_url = lookup("DATABASE_URL")
            .filter(|url| !url.is_empty())
            .ok_or(ConfigError::MissingDatabaseUrl)?;
        let port = match lookup("API_PORT") {
            None => DEFAULT_PORT,
            Some(value) => value
                .parse()
                .ok()
                .filter(|port| *port != 0)
                .ok_or(ConfigError::InvalidPort)?,
        };
        let cookie_secure = lookup("COOKIE_SECURE").is_none_or(|v| v != "false");
        let upload_dir = lookup("UPLOAD_DIR")
            .filter(|dir| !dir.is_empty())
            .unwrap_or_else(|| DEFAULT_UPLOAD_DIR.to_owned())
            .into();
        Ok(Self {
            database_url,
            port,
            cookie_secure,
            upload_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
        Config::from_lookup(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn uses_default_port() {
        let config = config(&[("DATABASE_URL", "postgres://x")]).unwrap();
        assert_eq!(config.port, DEFAULT_PORT);
    }

    #[test]
    fn cookie_is_secure_unless_explicitly_disabled() {
        let with = |v: &str| config(&[("DATABASE_URL", "postgres://x"), ("COOKIE_SECURE", v)]);
        assert!(
            config(&[("DATABASE_URL", "postgres://x")])
                .unwrap()
                .cookie_secure
        );
        assert!(with("1").unwrap().cookie_secure);
        assert!(!with("false").unwrap().cookie_secure);
    }

    #[test]
    fn requires_database_url() {
        assert_eq!(config(&[]).unwrap_err(), ConfigError::MissingDatabaseUrl);
        assert_eq!(
            config(&[("DATABASE_URL", "")]).unwrap_err(),
            ConfigError::MissingDatabaseUrl
        );
    }

    #[test]
    fn rejects_invalid_port() {
        for port in ["0", "65536", "abc"] {
            let result = config(&[("DATABASE_URL", "postgres://x"), ("API_PORT", port)]);
            assert_eq!(result.unwrap_err(), ConfigError::InvalidPort, "{port}");
        }
    }

    #[test]
    fn debug_hides_database_url() {
        let config = config(&[("DATABASE_URL", "postgres://u:secreto@h/db")]).unwrap();
        assert!(!format!("{config:?}").contains("secreto"));
    }
}
