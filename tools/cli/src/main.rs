mod api_bind;
#[cfg(not(windows))]
mod deploy;
mod dev;
#[cfg(not(windows))]
mod dev_tools;
mod doctor;
#[cfg_attr(windows, allow(dead_code))]
mod fmt_cmd;
mod fullstack;
mod lsp;
#[cfg(not(windows))]
mod managed;
mod manifest;
#[cfg_attr(windows, allow(dead_code))]
mod packages;
#[cfg(not(windows))]
mod packages_signed;
mod scaffold_core;
#[cfg(not(windows))]
mod ssg;
#[cfg(target_os = "linux")]
mod store_backup;
#[cfg(windows)]
mod windows_workspace;

#[cfg(not(windows))]
include!("unix_main.rs");
#[cfg(windows)]
include!("windows_main.rs");
