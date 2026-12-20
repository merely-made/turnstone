use super::*;

pub(super) fn addresses(snapshot: &crate::place::OfflinePlaceSnapshot) -> Vec<String> {
    let mut addresses: Vec<String> = snapshot.shared.addresses().map(str::to_string).collect();
    addresses.sort();
    addresses
}
