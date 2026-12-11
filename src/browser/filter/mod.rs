//! Load filtering: [`adblock`] blocks ad and tracker requests, [`content_filter`]
//! whole subresource categories, [`link_cleaning`] strips tracking parameters.

pub mod adblock;
pub mod content_filter;
pub(super) mod link_cleaning;
