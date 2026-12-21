pub(crate) fn is_fetchable(address: &str) -> bool {
    fetch::is_fetchable(address) || crate::nomadnet::parse_address(address).is_some()
}

pub(crate) use crate::browser::is_http_address;
