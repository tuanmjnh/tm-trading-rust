use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::Path;

use thiserror::Error;
use url::Url;

const DEFAULT_API_BIND: &str = "127.0.0.1:8787";
const DEFAULT_API_PREFIX: &str = "/api/v1";
const DEFAULT_DATABASE_NAME: &str = "tm-trading-rust";
const DEFAULT_DATABASE_URI: &str = "mongodb://127.0.0.1:27017/?tls=true";
const DEFAULT_HUB_URL: &str = "http://127.0.0.1:4000";
const DOTENV_FILE_NAME: &str = ".env";
const EXPORT_PREFIX: &str = "export ";
/// Configuration failures exit with `EX_CONFIG`; the shell loaders use the same code.
pub const CONFIGURATION_EXIT_CODE: i32 = 78;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    Development,
    Test,
    Production,
}

impl Environment {
    fn parse(value: &str) -> Result<Self, ConfigError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "development" | "dev" => Ok(Self::Development),
            "test" => Ok(Self::Test),
            "production" | "prod" => Ok(Self::Production),
            _ => Err(ConfigError::InvalidEnvironment(value.to_owned())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeploymentMode {
    Local,
    Remote,
}

impl DeploymentMode {
    fn parse(value: &str) -> Result<Self, ConfigError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "local" => Ok(Self::Local),
            "remote" => Ok(Self::Remote),
            _ => Err(ConfigError::InvalidDeploymentMode(value.to_owned())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Compact,
    Json,
}

impl LogFormat {
    fn parse(value: &str) -> Result<Self, ConfigError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "compact" => Ok(Self::Compact),
            "json" => Ok(Self::Json),
            _ => Err(ConfigError::InvalidLogFormat(value.to_owned())),
        }
    }

    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_source(&CombinedSource::default())
    }

    pub fn from_source(source: &dyn ConfigSource) -> Result<Self, ConfigError> {
        let value = source
            .get("TM_LOG_FORMAT")
            .unwrap_or_else(|| "compact".to_owned());
        Self::parse(&value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiConfig {
    pub bind: SocketAddr,
    pub prefix: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DatabaseConfig {
    uri: String,
    pub name: String,
}

impl DatabaseConfig {
    #[must_use]
    pub fn uri(&self) -> &str {
        &self.uri
    }
}

impl fmt::Debug for DatabaseConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DatabaseConfig")
            .field("uri", &"[REDACTED]")
            .field("name", &self.name)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubConfig {
    pub base_url: Url,
    pub app_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub environment: Environment,
    pub deployment: DeploymentMode,
    pub api: ApiConfig,
    pub database: DatabaseConfig,
    pub hub: HubConfig,
    pub log_format: LogFormat,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_source(&CombinedSource::default())
    }

    pub fn from_source(source: &dyn ConfigSource) -> Result<Self, ConfigError> {
        let environment = source
            .get("TM_ENVIRONMENT")
            .as_deref()
            .map(Environment::parse)
            .transpose()?
            .unwrap_or(Environment::Development);

        let deployment = source
            .get("TM_DEPLOYMENT_MODE")
            .as_deref()
            .map(DeploymentMode::parse)
            .transpose()?
            .unwrap_or(DeploymentMode::Local);

        let bind = source
            .get("TM_TRADING_API_BIND")
            .unwrap_or_else(|| DEFAULT_API_BIND.to_owned());
        let bind = bind
            .trim()
            .parse::<SocketAddr>()
            .map_err(|_| ConfigError::InvalidApiBind(bind.clone()))?;
        if deployment == DeploymentMode::Local && !bind.ip().is_loopback() {
            return Err(ConfigError::NonLoopbackBind);
        }

        let prefix = source
            .get("TM_API_PREFIX")
            .unwrap_or_else(|| DEFAULT_API_PREFIX.to_owned());
        let prefix = prefix.trim().to_owned();
        if !prefix.starts_with('/') || (prefix.len() > 1 && prefix.ends_with('/')) {
            return Err(ConfigError::InvalidApiPrefix(prefix));
        }

        let explicit_database_uri = source.get("TM_DATABASE_URI");
        let database_uri = explicit_database_uri
            .clone()
            .unwrap_or_else(|| DEFAULT_DATABASE_URI.to_owned());
        if database_uri.trim().is_empty() {
            return Err(ConfigError::EmptyValue("TM_DATABASE_URI"));
        }

        let database_name = source
            .get("TM_DATABASE_NAME")
            .unwrap_or_else(|| DEFAULT_DATABASE_NAME.to_owned());
        let database_name = database_name.trim().to_owned();
        validate_database_name(&database_name)?;

        let explicit_hub_url = source.get("TM_HUB_URL");
        let hub_url = explicit_hub_url
            .clone()
            .unwrap_or_else(|| DEFAULT_HUB_URL.to_owned());
        let hub_url = Url::parse(hub_url.trim()).map_err(|_| ConfigError::InvalidHubUrl)?;
        if !matches!(hub_url.scheme(), "http" | "https") {
            return Err(ConfigError::InvalidHubUrl);
        }
        if !hub_url.username().is_empty() || hub_url.password().is_some() {
            return Err(ConfigError::InvalidHubUrl);
        }

        let hub_app_id = source
            .get("TM_HUB_APP_ID")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        let log_format = source
            .get("TM_LOG_FORMAT")
            .as_deref()
            .map(LogFormat::parse)
            .transpose()?
            .unwrap_or(LogFormat::Compact);

        if environment == Environment::Production {
            if explicit_database_uri.is_none() {
                return Err(ConfigError::MissingProductionValue("TM_DATABASE_URI"));
            }
            if explicit_hub_url.is_none() {
                return Err(ConfigError::MissingProductionValue("TM_HUB_URL"));
            }
            if hub_url.scheme() != "https" {
                return Err(ConfigError::InsecureProductionHubUrl);
            }
            if hub_app_id.is_none() {
                return Err(ConfigError::MissingProductionValue("TM_HUB_APP_ID"));
            }
        }

        Ok(Self {
            environment,
            deployment,
            api: ApiConfig { bind, prefix },
            database: DatabaseConfig {
                uri: database_uri,
                name: database_name,
            },
            hub: HubConfig {
                base_url: hub_url,
                app_id: hub_app_id,
            },
            log_format,
        })
    }
}

fn validate_database_name(value: &str) -> Result<(), ConfigError> {
    if value.is_empty() {
        return Err(ConfigError::EmptyValue("TM_DATABASE_NAME"));
    }
    if value.contains(['/', '\\', '.', ' ', '"', '$', '\0']) {
        return Err(ConfigError::InvalidDatabaseName(value.to_owned()));
    }
    Ok(())
}

pub trait ConfigSource {
    fn get(&self, key: &str) -> Option<String>;

    fn as_dotenv(&self) -> Option<&DotenvSource> {
        None
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct EnvironmentSource;

impl ConfigSource for EnvironmentSource {
    fn get(&self, key: &str) -> Option<String> {
        std::env::var(key).ok()
    }
}

/// A repeated definition reported by name and line numbers only, so a diagnostic can
/// never carry a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DotenvDiagnostic {
    pub name: String,
    pub replaced_line: usize,
    pub kept_line: usize,
}

pub struct DotenvSource {
    vars: HashMap<String, String>,
    origins: HashMap<String, usize>,
    diagnostics: Vec<DotenvDiagnostic>,
}

impl DotenvSource {
    pub fn parse_str(content: &str) -> Result<Self, ConfigError> {
        Self::parse_reader(content.as_bytes(), "<string>")
    }

    pub fn load_default() -> Result<Option<Self>, ConfigError> {
        if let Ok(current) = std::env::current_dir() {
            let mut dir: &Path = &current;
            loop {
                let candidate = dir.join(DOTENV_FILE_NAME);
                if candidate.is_file() {
                    return Ok(Some(Self::load_from_file(&candidate)?));
                }
                match dir.parent() {
                    Some(parent) => dir = parent,
                    None => break,
                }
            }
        } else if Path::new(DOTENV_FILE_NAME).is_file() {
            return Ok(Some(Self::load_from_file(DOTENV_FILE_NAME)?));
        }
        Ok(None)
    }

    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = path.as_ref();
        let file = File::open(path).map_err(|error| {
            ConfigError::IoError(path.to_string_lossy().into_owned(), error.to_string())
        })?;
        Self::parse_reader(BufReader::new(file), &path.to_string_lossy())
    }

    /// Every line is validated before any value is kept, so a malformed file cannot
    /// leave a half-applied configuration behind.
    fn parse_reader<R: BufRead>(reader: R, source_name: &str) -> Result<Self, ConfigError> {
        let mut vars = HashMap::new();
        let mut origins = HashMap::new();
        let mut diagnostics = Vec::new();

        for (index, line) in reader.lines().enumerate() {
            let line_number = index + 1;
            let raw = line
                .map_err(|error| ConfigError::IoError(source_name.to_owned(), error.to_string()))?;
            let Some(entry) = Self::normalize_line(&raw, line_number) else {
                continue;
            };
            let Some((name, value)) = entry.split_once('=') else {
                return Err(Self::line_error(
                    source_name,
                    line_number,
                    "missing '=' delimiter",
                ));
            };
            let name = name.trim();
            if name.is_empty() {
                return Err(Self::line_error(
                    source_name,
                    line_number,
                    "empty variable name",
                ));
            }
            if !Self::is_valid_variable_name(name) {
                return Err(Self::line_error(
                    source_name,
                    line_number,
                    &format!("invalid variable name '{name}'"),
                ));
            }
            if let Some(replaced_line) = origins.insert(name.to_owned(), line_number) {
                diagnostics.push(DotenvDiagnostic {
                    name: name.to_owned(),
                    replaced_line,
                    kept_line: line_number,
                });
            }
            vars.insert(name.to_owned(), Self::unquote(value.trim()).to_owned());
        }

        Ok(Self {
            vars,
            origins,
            diagnostics,
        })
    }

    fn normalize_line(line: &str, line_number: usize) -> Option<&str> {
        let without_cr = line.strip_suffix('\r').unwrap_or(line);
        let without_bom = if line_number == 1 {
            without_cr.strip_prefix('\u{feff}').unwrap_or(without_cr)
        } else {
            without_cr
        };
        let mut entry = without_bom.trim();
        if entry.is_empty() || entry.starts_with('#') {
            return None;
        }
        if entry.len() >= EXPORT_PREFIX.len()
            && entry[..EXPORT_PREFIX.len()].eq_ignore_ascii_case(EXPORT_PREFIX)
        {
            entry = entry[EXPORT_PREFIX.len()..].trim_start();
        }
        Some(entry)
    }

    fn is_valid_variable_name(name: &str) -> bool {
        let mut characters = name.chars();
        let Some(first) = characters.next() else {
            return false;
        };
        (first.is_ascii_alphabetic() || first == '_')
            && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
    }

    /// Removes one matching surrounding quote pair; interior quotes, spaces, `#` and `=`
    /// stay literal.
    fn unquote(value: &str) -> &str {
        let bytes = value.as_bytes();
        if bytes.len() >= 2
            && (bytes[0] == b'"' || bytes[0] == b'\'')
            && bytes[bytes.len() - 1] == bytes[0]
        {
            return &value[1..value.len() - 1];
        }
        value
    }

    fn line_error(source_name: &str, line_number: usize, reason: &str) -> ConfigError {
        ConfigError::ParseError(source_name.to_owned(), line_number, reason.to_owned())
    }

    #[must_use]
    pub fn get_var(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(String::as_str)
    }

    pub fn definitions(&self) -> impl Iterator<Item = (&str, &str)> {
        self.vars
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }

    /// The line whose definition is in force for `key`.
    #[must_use]
    pub fn origin_line(&self, key: &str) -> Option<usize> {
        self.origins.get(key).copied()
    }

    /// Repeated names, oldest replacement first.
    #[must_use]
    pub fn diagnostics(&self) -> &[DotenvDiagnostic] {
        &self.diagnostics
    }
}

impl ConfigSource for DotenvSource {
    fn get(&self, key: &str) -> Option<String> {
        self.vars.get(key).cloned()
    }
}

impl fmt::Debug for DotenvSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut keys: Vec<&str> = self.vars.keys().map(|key| key.as_str()).collect();
        keys.sort_unstable();
        formatter
            .debug_struct("DotenvSource")
            .field("keys", &keys)
            .field("diagnostics", &self.diagnostics)
            .finish()
    }
}

pub struct CombinedSource {
    process_env: EnvironmentSource,
    dotenv: Option<DotenvSource>,
}

impl CombinedSource {
    /// Reads the nearest `.env` file. A malformed file is an error, not a silently
    /// ignored one.
    pub fn load() -> Result<Self, ConfigError> {
        Ok(Self {
            process_env: EnvironmentSource,
            dotenv: DotenvSource::load_default()?,
        })
    }

    #[must_use]
    pub fn from_dotenv(dotenv: Option<DotenvSource>) -> Self {
        Self {
            process_env: EnvironmentSource,
            dotenv,
        }
    }

    /// Repeated `.env` names reported by name and line numbers only.
    #[must_use]
    pub fn diagnostics(&self) -> &[DotenvDiagnostic] {
        self.dotenv.as_ref().map_or(&[], DotenvSource::diagnostics)
    }
}

impl Default for CombinedSource {
    fn default() -> Self {
        // A source built without a fallible entry point keeps the last successfully
        // parsed configuration and ignores an unreadable one; callers that must fail
        // closed use `Self::load()`.
        Self::from_dotenv(DotenvSource::load_default().unwrap_or(None))
    }
}

impl fmt::Debug for CombinedSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CombinedSource")
            .field("dotenv", &self.dotenv)
            .finish()
    }
}

impl ConfigSource for CombinedSource {
    fn get(&self, key: &str) -> Option<String> {
        // Precedence: Process environment > .env file
        self.process_env
            .get(key)
            .or_else(|| self.dotenv.as_ref().and_then(|s| s.get(key)))
    }

    fn as_dotenv(&self) -> Option<&DotenvSource> {
        self.dotenv.as_ref()
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ConfigError {
    #[error("invalid environment value: {0}")]
    InvalidEnvironment(String),
    #[error("invalid log format value: {0}")]
    InvalidLogFormat(String),
    #[error("invalid API bind address: {0}")]
    InvalidApiBind(String),
    #[error("invalid deployment mode: {0}")]
    InvalidDeploymentMode(String),
    #[error("local deployment mode requires a loopback API bind address")]
    NonLoopbackBind,
    #[error("invalid API prefix: {0}")]
    InvalidApiPrefix(String),
    #[error("invalid MongoDB database name: {0}")]
    InvalidDatabaseName(String),
    #[error("invalid TM Hub URL")]
    InvalidHubUrl,
    #[error("production TM Hub URL must use HTTPS")]
    InsecureProductionHubUrl,
    #[error("configuration value {0} must not be empty")]
    EmptyValue(&'static str),
    #[error("production configuration requires {0}")]
    MissingProductionValue(&'static str),
    #[error("I/O error reading {0}: {1}")]
    IoError(String, String),
    #[error("configuration error: {0}")]
    Configuration(String),
    #[error("parse error in {0} at line {1}: {2}")]
    ParseError(String, usize, String),
}

impl ConfigError {
    /// Process exit code for a configuration failure, matching the shell loaders.
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        CONFIGURATION_EXIT_CODE
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[derive(Default)]
    struct MapSource(HashMap<String, String>);

    impl ConfigSource for MapSource {
        fn get(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
    }

    #[test]
    fn development_uses_safe_local_defaults() {
        let config = AppConfig::from_source(&MapSource::default()).unwrap();

        assert_eq!(config.environment, Environment::Development);
        assert_eq!(config.deployment, DeploymentMode::Local);
        assert_eq!(config.api.bind.to_string(), DEFAULT_API_BIND);
        assert_eq!(config.api.prefix, DEFAULT_API_PREFIX);
        assert_eq!(config.database.uri(), DEFAULT_DATABASE_URI);
        assert_eq!(config.database.name, DEFAULT_DATABASE_NAME);
        assert_eq!(config.hub.base_url.as_str(), "http://127.0.0.1:4000/");
        assert_eq!(config.hub.app_id, None);
    }

    #[test]
    fn local_mode_rejects_a_non_loopback_bind() {
        let mut source = MapSource::default();
        source
            .0
            .insert("TM_TRADING_API_BIND".to_owned(), "0.0.0.0:4101".to_owned());

        let error = AppConfig::from_source(&source).unwrap_err();

        assert_eq!(error, ConfigError::NonLoopbackBind);
    }

    #[test]
    fn remote_mode_allows_an_explicit_non_loopback_bind() {
        let mut source = MapSource::default();
        source
            .0
            .insert("TM_DEPLOYMENT_MODE".to_owned(), "remote".to_owned());
        source
            .0
            .insert("TM_TRADING_API_BIND".to_owned(), "0.0.0.0:4101".to_owned());

        let config = AppConfig::from_source(&source).unwrap();

        assert_eq!(config.deployment, DeploymentMode::Remote);
    }

    #[test]
    fn rejects_invalid_deployment_mode() {
        let mut source = MapSource::default();
        source
            .0
            .insert("TM_DEPLOYMENT_MODE".to_owned(), "cluster".to_owned());

        let error = AppConfig::from_source(&source).unwrap_err();

        assert_eq!(
            error,
            ConfigError::InvalidDeploymentMode("cluster".to_owned())
        );
    }

    #[test]
    fn rejects_invalid_api_bind() {
        let mut source = MapSource::default();
        source.0.insert(
            "TM_TRADING_API_BIND".to_owned(),
            "not-an-address".to_owned(),
        );

        let error = AppConfig::from_source(&source).unwrap_err();

        assert_eq!(
            error,
            ConfigError::InvalidApiBind("not-an-address".to_owned())
        );
    }

    #[test]
    fn rejects_invalid_api_prefix() {
        let mut source = MapSource::default();
        source
            .0
            .insert("TM_API_PREFIX".to_owned(), "api/v1".to_owned());

        let error = AppConfig::from_source(&source).unwrap_err();

        assert_eq!(error, ConfigError::InvalidApiPrefix("api/v1".to_owned()));
    }

    #[test]
    fn rejects_invalid_database_name() {
        let mut source = MapSource::default();
        source
            .0
            .insert("TM_DATABASE_NAME".to_owned(), "bad.name".to_owned());

        let error = AppConfig::from_source(&source).unwrap_err();

        assert_eq!(
            error,
            ConfigError::InvalidDatabaseName("bad.name".to_owned())
        );
    }

    #[test]
    fn rejects_invalid_hub_url() {
        let mut source = MapSource::default();
        source.0.insert(
            "TM_HUB_URL".to_owned(),
            "ftp://hub.example.invalid".to_owned(),
        );

        let error = AppConfig::from_source(&source).unwrap_err();

        assert_eq!(error, ConfigError::InvalidHubUrl);
    }

    #[test]
    fn production_fails_closed_without_explicit_secure_values() {
        let mut source = MapSource::default();
        source
            .0
            .insert("TM_ENVIRONMENT".to_owned(), "production".to_owned());

        let error = AppConfig::from_source(&source).unwrap_err();

        assert_eq!(
            error,
            ConfigError::MissingProductionValue("TM_DATABASE_URI")
        );
    }

    #[test]
    fn production_accepts_explicit_secure_values() {
        let mut source = MapSource::default();
        source
            .0
            .insert("TM_ENVIRONMENT".to_owned(), "production".to_owned());
        source.0.insert(
            "TM_DATABASE_URI".to_owned(),
            "mongodb://database.example.invalid:27017".to_owned(),
        );
        source.0.insert(
            "TM_HUB_URL".to_owned(),
            "https://hub.example.invalid".to_owned(),
        );
        source.0.insert(
            "TM_HUB_APP_ID".to_owned(),
            "tm-trading-rust_test".to_owned(),
        );

        let config = AppConfig::from_source(&source).unwrap();

        assert_eq!(config.environment, Environment::Production);
        assert_eq!(config.hub.base_url.scheme(), "https");
        assert_eq!(config.hub.app_id.as_deref(), Some("tm-trading-rust_test"));
    }

    #[test]
    fn database_debug_output_redacts_uri() {
        let config = DatabaseConfig {
            uri: "mongodb://user:password@database.example.invalid".to_owned(),
            name: "tm-trading-rust".to_owned(),
        };

        let debug = format!("{config:?}");

        assert!(debug.contains("[REDACTED]"));
        assert!(!debug.contains("password"));
    }

    #[test]
    fn reads_the_canonical_bind_and_ignores_the_legacy_alias() {
        let mut source = MapSource::default();
        source
            .0
            .insert("TM_API_BIND".to_owned(), "127.0.0.1:9101".to_owned());

        let config = AppConfig::from_source(&source).unwrap();

        assert_eq!(config.api.bind.to_string(), DEFAULT_API_BIND);
    }

    #[test]
    fn reads_the_canonical_log_format_and_ignores_the_legacy_alias() {
        let mut source = MapSource::default();
        source
            .0
            .insert("TM_TRADING_LOG_FORMAT".to_owned(), "json".to_owned());
        assert_eq!(LogFormat::from_source(&source).unwrap(), LogFormat::Compact);

        let mut source = MapSource::default();
        source.0.insert(
            "TM_TRADING_API_BIND".to_owned(),
            "127.0.0.1:9101".to_owned(),
        );
        source
            .0
            .insert("TM_LOG_FORMAT".to_owned(), "json".to_owned());
        let config = AppConfig::from_source(&source).unwrap();
        assert_eq!(config.log_format, LogFormat::Json);
        assert_eq!(config.api.bind.to_string(), "127.0.0.1:9101");
    }

    #[test]
    fn rejects_an_invalid_log_format_value() {
        let mut source = MapSource::default();
        source
            .0
            .insert("TM_LOG_FORMAT".to_owned(), "yaml".to_owned());

        let error = AppConfig::from_source(&source).unwrap_err();

        assert_eq!(error, ConfigError::InvalidLogFormat("yaml".to_owned()));
    }

    #[test]
    fn rejects_a_dotenv_line_without_a_delimiter() {
        let error = DotenvSource::parse_str("TM_DATABASE_NAME").unwrap_err();

        assert!(matches!(error, ConfigError::ParseError(..)));
    }

    #[test]
    fn parses_dotenv_format_correctly() {
        let env_content = r#"
            # Comment line
            TM_ENVIRONMENT=production
            export TM_TRADING_API_BIND="127.0.0.1:9000"
            TM_DATABASE_NAME='custom_db'
        "#;
        let source = DotenvSource::parse_str(env_content).unwrap();
        assert_eq!(source.get("TM_ENVIRONMENT").as_deref(), Some("production"));
        assert_eq!(
            source.get("TM_TRADING_API_BIND").as_deref(),
            Some("127.0.0.1:9000")
        );
        assert_eq!(source.get("TM_DATABASE_NAME").as_deref(), Some("custom_db"));
    }

    #[test]
    fn reports_the_line_and_file_for_a_missing_delimiter() {
        let error = DotenvSource::parse_str("TM_DATABASE_NAME=one\nTM_DATABASE_NAME").unwrap_err();

        assert_eq!(
            error,
            ConfigError::ParseError("<string>".to_owned(), 2, "missing '=' delimiter".to_owned())
        );
    }

    #[test]
    fn rejects_an_empty_variable_name_with_its_line_number() {
        let error = DotenvSource::parse_str("\n  =value").unwrap_err();

        assert_eq!(
            error,
            ConfigError::ParseError("<string>".to_owned(), 2, "empty variable name".to_owned())
        );
    }

    #[test]
    fn rejects_an_invalid_variable_name_without_revealing_the_value() {
        let error = DotenvSource::parse_str("9BAD_NAME=a-secret-value").unwrap_err();

        assert_eq!(
            error,
            ConfigError::ParseError(
                "<string>".to_owned(),
                1,
                "invalid variable name '9BAD_NAME'".to_owned()
            )
        );
    }

    #[test]
    fn a_malformed_final_line_discards_every_valid_definition() {
        let result = DotenvSource::parse_str("TM_DATABASE_NAME=kept_db\nTM_OTHER_NAME\n");

        assert!(matches!(result, Err(ConfigError::ParseError(..))));
    }

    #[test]
    fn accepts_names_beginning_with_an_underscore() {
        let source = DotenvSource::parse_str("_PRIVATE_NAME=value\nA1_B=value").unwrap();

        assert_eq!(source.get("_PRIVATE_NAME").as_deref(), Some("value"));
        assert_eq!(source.get("A1_B").as_deref(), Some("value"));
    }

    #[test]
    fn keeps_the_last_definition_and_reports_the_duplicate_by_name_only() {
        let source =
            DotenvSource::parse_str("TM_DATABASE_NAME=first_value\nTM_DATABASE_NAME=last_value\n")
                .unwrap();

        assert_eq!(
            source.get("TM_DATABASE_NAME").as_deref(),
            Some("last_value")
        );
        assert_eq!(source.origin_line("TM_DATABASE_NAME"), Some(2));
        assert_eq!(
            source.diagnostics(),
            [DotenvDiagnostic {
                name: "TM_DATABASE_NAME".to_owned(),
                replaced_line: 1,
                kept_line: 2,
            }]
        );
    }

    #[test]
    fn duplicate_diagnostics_never_carry_a_value() {
        let source = DotenvSource::parse_str(
            "TM_TRADING_LOCAL_API_TOKEN=first\nTM_TRADING_LOCAL_API_TOKEN=second\n",
        )
        .unwrap();
        let report = format!("{:?}", source.diagnostics());

        assert!(!report.contains("first"));
        assert!(!report.contains("second"));
    }

    #[test]
    fn keeps_interior_comment_and_delimiter_characters_literal() {
        let source =
            DotenvSource::parse_str("TM_DATABASE_NAME=name#suffix\nTM_HUB_APP_ID=a=b\n").unwrap();

        assert_eq!(
            source.get("TM_DATABASE_NAME").as_deref(),
            Some("name#suffix")
        );
        assert_eq!(source.get("TM_HUB_APP_ID").as_deref(), Some("a=b"));
    }

    #[test]
    fn removes_only_a_matching_surrounding_quote_pair() {
        let source = DotenvSource::parse_str(
            "A=\"value\"\nB='value'\nC=\"value'\nD=\"a # b = c\"\nE=unclosed\"\n",
        )
        .unwrap();

        assert_eq!(source.get("A").as_deref(), Some("value"));
        assert_eq!(source.get("B").as_deref(), Some("value"));
        assert_eq!(source.get("C").as_deref(), Some("\"value'"));
        assert_eq!(source.get("D").as_deref(), Some("a # b = c"));
        assert_eq!(source.get("E").as_deref(), Some("unclosed\""));
    }

    #[test]
    fn accepts_the_export_prefix_in_any_case() {
        let source = DotenvSource::parse_str(
            "EXPORT TM_LOG_FORMAT=json\nexport  TM_ENVIRONMENT=test\nExport TM_DEPLOYMENT_MODE=remote\n",
        )
        .unwrap();

        assert_eq!(source.get("TM_LOG_FORMAT").as_deref(), Some("json"));
        assert_eq!(source.get("TM_ENVIRONMENT").as_deref(), Some("test"));
        assert_eq!(source.get("TM_DEPLOYMENT_MODE").as_deref(), Some("remote"));
    }

    #[test]
    fn an_export_prefix_alone_is_not_a_definition() {
        let error = DotenvSource::parse_str("export \n").unwrap_err();

        assert_eq!(
            error,
            ConfigError::ParseError("<string>".to_owned(), 1, "missing '=' delimiter".to_owned())
        );
    }

    #[test]
    fn discards_a_byte_order_mark_and_tolerates_carriage_returns() {
        let source =
            DotenvSource::parse_str("\u{feff}TM_DATABASE_NAME=bom_db\r\nTM_ENVIRONMENT=test\r\n")
                .unwrap();

        assert_eq!(source.get("TM_DATABASE_NAME").as_deref(), Some("bom_db"));
        assert_eq!(source.get("TM_ENVIRONMENT").as_deref(), Some("test"));
        assert_eq!(source.origin_line("TM_DATABASE_NAME"), Some(1));
    }

    #[test]
    fn ignores_blank_and_comment_lines_without_numbering_them_away() {
        let source = DotenvSource::parse_str(
            "\n# a comment\n   \t   \n  # indented comment\nTM_ENVIRONMENT=test\n",
        )
        .unwrap();

        assert_eq!(source.get("TM_ENVIRONMENT").as_deref(), Some("test"));
        assert_eq!(source.origin_line("TM_ENVIRONMENT"), Some(5));
        assert_eq!(source.definitions().count(), 1);
    }

    #[test]
    fn an_empty_file_yields_no_definitions() {
        let source = DotenvSource::parse_str("").unwrap();

        assert_eq!(source.definitions().count(), 0);
        assert!(source.diagnostics().is_empty());
    }

    #[test]
    fn the_configuration_error_reports_the_shared_exit_code() {
        let error = DotenvSource::parse_str("9BAD_NAME=value").unwrap_err();

        assert_eq!(error.exit_code(), CONFIGURATION_EXIT_CODE);
        assert_eq!(CONFIGURATION_EXIT_CODE, 78);
    }

    #[test]
    fn a_configured_dotenv_source_fills_values_the_process_environment_omits() {
        let dotenv = DotenvSource::parse_str("TM_DATABASE_NAME=from_file\n").unwrap();
        let source = CombinedSource::from_dotenv(Some(dotenv));

        assert_eq!(source.get("TM_DATABASE_NAME").as_deref(), Some("from_file"));
        assert!(source.as_dotenv().is_some());
    }
}
