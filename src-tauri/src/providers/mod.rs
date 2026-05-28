pub mod codex;
pub mod codex_usage;

use crate::models::ProviderStatus;

pub trait ProviderAdapter {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn health(&self) -> ProviderStatus;
}
