//! Application services shared by the HTTP routes and the MCP tools. These
//! own the product decisions (profile rules, existing-copy reuse, request
//! approval) so no interface re-implements them.

pub mod acquisitions;
pub mod books;
pub mod delivery;
pub mod library_files;
pub mod reader;
pub mod recommendations;
pub mod releases;
pub mod requests;
pub mod sharing;
pub mod users;
