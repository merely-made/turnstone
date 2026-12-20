use super::*;

pub fn denizen_url(subject: Subject) -> String {
    format!("mere://denizen/{}", &subject.to_hex()[..16])
}
