//! Tie one footer to the operation that took the local graph. While storage
//! owns the graph no other command can take it. Replacing the owner drops
//! the receipt with the rest of its private clip state.
use super::{Job, PANE, TreePage, Uuid};
use std::{cell::Cell, rc::Rc};

type Scope = (Uuid, String);
pub(super) struct Receipt {
    owner: Scope,
    pending: String,
    done: &'static str,
    // Keep/Share additionally require *this* capture to have succeeded.
    kept: Option<Rc<Cell<bool>>>,
}

pub(super) fn start(page: &TreePage, job: &Job) -> Option<(Scope, &'static str)> {
    let done = match job {
        Job::Insert(_) => "Citation saved · expand the note to Edit or return to Source",
        Job::EditNote(..) => "Private note saved · Refresh to view the new edition",
        Job::Group(_) => "Set saved · use Members to navigate",
        Job::Ungroup(_) => "Set removed · retained clips and other sets unchanged",
        Job::ClipsHere(_) | Job::Return(_) => "Kept selection attached to the original graph",
        Job::Tag(..) | Job::Note(..) | Job::Link(..) | Job::Undo(_) => {
            "Associations saved · reference only"
        },
        _ => return None,
    };
    let product = page.product.as_ref()?;
    if product.saving {
        return None;
    }
    Some((product.retained_scope()?, done))
}

pub(super) fn track(
    page: &TreePage,
    owner: Scope,
    done: &'static str,
    kept: Option<Rc<Cell<bool>>>,
) {
    // A paired editor or a jump to Source does not start a graph save.
    if !page
        .product
        .as_ref()
        .is_some_and(|p| p.saving && p.retained_scope().is_none())
    {
        return;
    }
    let pending = page.shared.parts.borrow_mut().get(PANE).status.clone();
    page.shared.reading.borrow_mut().clip_sets.save = Some(Receipt {
        owner,
        pending,
        done,
        kept,
    });
}

pub(super) fn poll(page: &TreePage, scope: &Scope) {
    let Some(product) = page.product.as_ref().filter(|p| !p.saving) else {
        return;
    };
    let shared = &page.shared;
    let Some(receipt) = shared.reading.borrow_mut().clip_sets.save.take() else {
        return;
    };
    if &receipt.owner != scope {
        return;
    }
    #[cfg(feature = "remote")]
    if let Some(saved) = receipt.kept.as_ref() {
        shared.contributions.borrow_mut().finish_keep(saved);
        shared.dirty.set(true);
    }
    let mut views = shared.parts.borrow_mut();
    let status = &mut views.get(PANE).status;
    if *status != receipt.pending {
        return; // A newer selection or command owns the footer.
    }
    *status = if product.save_state == "saved"
        && receipt.kept.is_none_or(|confirmed| confirmed.get())
        && !product.status.contains("canvas refresh failed")
    {
        receipt.done.to_owned()
    } else {
        product.status.clone()
    };
    shared.dirty.set(true);
}
