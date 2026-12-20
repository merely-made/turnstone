pub(crate) type ServiceInit<T> =
    std::sync::LazyLock<Result<T, String>, Box<dyn FnOnce() -> Result<T, String> + Send>>;
