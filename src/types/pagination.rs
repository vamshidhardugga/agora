use serde::Deserialize;

const MAX_LIMIT: u32 = 100;

#[derive(Deserialize)]
#[serde(default)]
pub struct Pagination {
    limit: u32,
    offset: u32,
}

impl Default for Pagination {
    fn default() -> Self {
        Self {
            limit: MAX_LIMIT,
            offset: 0,
        }
    }
}

impl Pagination {
    pub fn limit(&self) -> i64 {
        self.limit.min(MAX_LIMIT).into()
    }
    pub fn offset(&self) -> i64 {
        self.offset.into()
    }
}
