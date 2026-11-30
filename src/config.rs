pub(crate) struct AppConfig {
    pub(crate) address: String,
    pub(crate) debug: bool,
    pub(crate) observability: shared::observability::ObservabilityConfig,
}

impl AppConfig {
    pub(crate) fn from_env() -> Result<Self, shared::Error> {
        let config = Self {
            address: std::env::var("APP_ADDR").unwrap_or_else(|_| "0.0.0.0:13000".to_owned()),
            debug: std::env::var("DEBUG")
                .is_ok_and(|value| value.trim().eq_ignore_ascii_case("true")),
            observability: shared::observability::ObservabilityConfig::from_lookup(|key| {
                std::env::var(key).ok()
            })?,
        };
        Ok(config)
    }
}
