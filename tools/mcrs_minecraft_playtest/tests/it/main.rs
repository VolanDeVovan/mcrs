#![expect(
    clippy::disallowed_types,
    clippy::disallowed_macros,
    clippy::indexing_slicing,
    reason = "the tests read the JSON that the command line prints, and indexing a JSON value yields null instead of a panic"
)]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fixture fails loudly"
)]
#![expect(
    clippy::disallowed_methods,
    reason = "the fixture puts its fake cargo in front of the PATH of the test"
)]

mod freshness;
mod lifecycle;
mod stand;
mod support;
mod upkeep;
