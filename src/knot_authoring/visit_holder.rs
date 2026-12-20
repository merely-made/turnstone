use super::*;

#[cfg(feature = "peers")]
pub(crate) fn visit_holder(
    dial: crate::place::lanes::HolderDial,
    wake: Wake,
) -> Result<Arc<KnotHub>, String> {
    KnotHub::visit(dial, wake)
}

#[cfg(not(feature = "peers"))]
pub(crate) fn visit_holder(
    dial: crate::place::lanes::HolderDial,
    _: Wake,
) -> Result<Arc<KnotHub>, String> {
    match dial {}
}
