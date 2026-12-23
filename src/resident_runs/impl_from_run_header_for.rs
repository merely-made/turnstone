use super::*;

impl From<&RunHeader> for DiskHeader {
    fn from(h: &RunHeader) -> Self {
        Self {
            started_at_ms: h.started_at_ms,
            resident: hex(&h.ticket.binding.id.0),
            subject: h.ticket.binding.subject.to_hex(),
            revision: crate::resident_admission::revision_text(&h.ticket.binding.revision),
            generation: h.ticket.binding.generation,
            lifecycle: format!("{:?}", h.ticket.binding.lifecycle),
            trigger: (&h.ticket.trigger).into(),
            required: h
                .ticket
                .required
                .iter()
                .map(|(c, m)| DiskRequirement {
                    cap: c.to_wire(),
                    mode: format!("{m:?}"),
                })
                .collect(),
            limits: h.limits.into(),
        }
    }
}
