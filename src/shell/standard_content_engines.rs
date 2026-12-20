use super::*;

pub(crate) fn standard_content_engines() -> SessionRegistry<Scene> {
    content_engines_with_remote(RemoteFetcher::shared())
}
