use super::KeptPageLinks;

impl KeptPageLinks {
    pub fn limits(&self) -> Vec<String> {
        let coverage = &self.coverage;
        let mut limits = Vec::new();
        if coverage.truncated {
            limits.push("The page was larger than the limit, so its end is missing.".to_owned());
        }
        if self.total_targets > self.shown.len() {
            limits.push(format!(
                "{} of {} linked addresses are on the canvas; every link is listed here.",
                self.shown.len(),
                self.total_targets
            ));
        }
        if self.total_occurrences > self.occurrences.len() {
            limits.push(format!(
                "{} of {} links were kept.",
                self.occurrences.len(),
                self.total_occurrences
            ));
        }
        let mut uninterpreted = coverage.data_blocks;
        if let Some(read) = &self.statements {
            uninterpreted = 0;
            if read.total > read.kept.len() {
                limits.push(format!(
                    "{} of {} statements in the page's data were kept.",
                    read.kept.len(),
                    read.total
                ));
            }
            limits.extend(read.unread.iter().map(|reason| {
                format!("A block of the page's data was kept but could not be read: {reason}")
            }));
        }
        for (count, one, many) in [
            (coverage.frames, "frame was not read", "frames were not read"),
            (
                coverage.shadow_roots,
                "component's inner content was not read",
                "components' inner content was not read",
            ),
            (
                coverage.closed_components,
                "component may hold content that cannot be read",
                "components may hold content that cannot be read",
            ),
            (coverage.hidden, "hidden part was left out", "hidden parts were left out"),
            (coverage.fields, "form field was left out", "form fields were left out"),
            (
                coverage.withheld_links,
                "link was withheld by your privacy settings or because it held a sign-in",
                "links were withheld by your privacy settings or because they held a sign-in",
            ),
            (coverage.other_links, "link is not a web address", "links are not web addresses"),
            (
                uninterpreted,
                "embedded data block was kept but not interpreted",
                "embedded data blocks were kept but not interpreted",
            ),
        ] {
            if count > 0 {
                limits.push(format!("{count} {}.", if count == 1 { one } else { many }));
            }
        }
        limits
    }
}
