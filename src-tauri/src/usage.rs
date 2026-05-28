use crate::models::UsageSource;

#[derive(Debug, Clone, PartialEq)]
pub struct UsageCandidate {
    pub source: UsageSource,
    pub usage_percent: Option<f64>,
}

pub fn choose_usage_snapshot(candidates: Vec<UsageCandidate>) -> Option<UsageCandidate> {
    candidates.into_iter().max_by_key(|candidate| {
        (
            candidate.usage_percent.is_some(),
            source_priority(candidate.source),
        )
    })
}

fn source_priority(source: UsageSource) -> u8 {
    match source {
        UsageSource::Official => 4,
        UsageSource::Status => 3,
        UsageSource::Hook => 2,
        UsageSource::Estimated => 1,
    }
}
