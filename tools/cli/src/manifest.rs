//! Strict, project-local TOML permission declarations for supported alpha effects.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tern_compiler::{effects::Report, syntax::Span, Error, Res};
use toml::Value;
#[derive(Debug, Default)]
pub struct Manifest {
    pub name: Option<String>,
    pub version: Option<String>,
    pub dependencies: BTreeMap<String, Dependency>,
    pub ports: BTreeSet<u16>,
    pub bearer: bool,
    pub tls: bool,
    pub hydration: bool,
    pub users: bool,
    pub db: bool,
    pub store: Option<String>,
    pub pg: Option<String>,
    pub pg_write: bool,
    pub redis: Option<String>,
    pub maria: Option<String>,
    pub maria_write: bool,
    pub mongo: Option<String>,
    pub mongo_write: bool,
    pub mongo_delete: bool,
    pub firestore: Option<String>,
    pub firestore_write: bool,
    pub firestore_http_read: bool,
    pub firestore_delete: bool,
    pub firestore_cloud: Option<String>,
    pub firestore_cloud_auth: Option<String>,
    pub firestore_cloud_write: bool,
    pub firestore_cloud_http_read: bool,
    pub firestore_cloud_delete: bool,
    pub read_files: BTreeSet<String>,
    pub process_args: bool,
    pub stdin_read: bool,
    pub api_contracts: BTreeMap<String, ApiGrant>,
    pub ui: bool,
    pub task: bool,
}
#[derive(Debug)]
pub struct ApiGrant {
    pub file: String,
    pub endpoint: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    pub path: String,
    pub version: String,
}
pub fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n != "std"
        && n.as_bytes()[0].is_ascii_alphabetic()
        && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
pub fn valid_version(v: &str) -> bool {
    let parts = v.split('.').collect::<Vec<_>>();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && (p.len() == 1 || !p.starts_with('0'))
                && p.parse::<u32>().is_ok()
        })
}
fn error(msg: impl Into<String>) -> Error {
    Error::at("TERN-E0403", Span::default(), msg)
}
fn boolean(v: &Value, key: &str) -> Res<bool> {
    v.as_bool()
        .ok_or_else(|| error(format!("{key} must be a Boolean")))
}
fn table<'a>(v: &'a Value, key: &str) -> Res<&'a toml::map::Map<String, Value>> {
    v.as_table()
        .ok_or_else(|| error(format!("{key} must be a TOML table")))
}
impl Manifest {
    /// Package manifests may not grant any capabilities. Deliberately exhaustively
    /// destructure this type: a newly added permission must be classified here
    /// before the package resolver can compile.
    pub fn has_capability_grants(&self) -> bool {
        let Self {
            name: _,
            version: _,
            dependencies: _,
            ports,
            bearer,
            tls,
            hydration,
            users,
            db,
            store,
            pg,
            pg_write,
            redis,
            maria,
            maria_write,
            mongo,
            mongo_write,
            mongo_delete,
            firestore,
            firestore_write,
            firestore_http_read,
            firestore_delete,
            firestore_cloud,
            firestore_cloud_auth,
            firestore_cloud_write,
            firestore_cloud_http_read,
            firestore_cloud_delete,
            read_files,
            process_args,
            stdin_read,
            api_contracts,
            ui,
            task,
        } = self;
        !ports.is_empty()
            || *bearer
            || *tls
            || *hydration
            || *users
            || *db
            || store.is_some()
            || pg.is_some()
            || *pg_write
            || redis.is_some()
            || maria.is_some()
            || *maria_write
            || mongo.is_some()
            || *mongo_write
            || *mongo_delete
            || firestore.is_some()
            || *firestore_write
            || *firestore_http_read
            || *firestore_delete
            || firestore_cloud.is_some()
            || firestore_cloud_auth.is_some()
            || *firestore_cloud_write
            || *firestore_cloud_http_read
            || *firestore_cloud_delete
            || !read_files.is_empty()
            || *process_args
            || *stdin_read
            || !api_contracts.is_empty()
            || *ui
            || *task
    }
    pub fn parse(src: &str) -> Res<Self> {
        let value = src
            .parse::<Value>()
            .map_err(|e| error(format!("invalid ternscript.toml: {e}")))?;
        let mut m = Self::default();
        for (k, v) in table(&value, "manifest")? {
            match k.as_str() {
                "project" => {
                    for (k, v) in table(v, "project")? {
                        if !["name", "version", "description"].contains(&k.as_str())
                            || v.as_str().is_none()
                        {
                            return Err(error(format!("unsupported project field {k}")));
                        }
                        if k == "name" {
                            m.name = v.as_str().map(str::to_owned);
                        }
                        if k == "version" {
                            m.version = v.as_str().map(str::to_owned);
                        }
                    }
                }
                "dependencies" => {
                    let deps = table(v, "dependencies")?;
                    if deps.len() > 32 {
                        return Err(error("at most 32 direct packages"));
                    }
                    for (n, v) in deps {
                        if !valid_name(n) {
                            return Err(error(format!("invalid package name {n}")));
                        }
                        let t = table(v, n)?;
                        if t.len() != 2 || !t.contains_key("path") || !t.contains_key("version") {
                            return Err(error(
                                "dependency requires exact path and version, no remote registry",
                            ));
                        }
                        let path = t["path"]
                            .as_str()
                            .ok_or_else(|| error("dependency path must be string"))?;
                        let version = t["version"]
                            .as_str()
                            .filter(|v| valid_version(v))
                            .ok_or_else(|| {
                                error("dependency requires exact numeric X.Y.Z version")
                            })?;
                        m.dependencies.insert(
                            n.clone(),
                            Dependency {
                                path: path.into(),
                                version: version.into(),
                            },
                        );
                    }
                }
                "permissions" => {
                    for (k, v) in table(v, "permissions")? {
                        match k.as_str() {
                            "network_listen" => {
                                let a = v.as_array().ok_or_else(|| {
                                    error("network_listen must be a string array")
                                })?;
                                if a.len() > 64 {
                                    return Err(error("at most 64 listen grants"));
                                }
                                for val in a {
                                    let addr = val.as_str().ok_or_else(|| {
                                        error("network_listen entries must be strings")
                                    })?;
                                    let port=addr.strip_prefix("127.0.0.1:").and_then(|s|s.parse::<u16>().ok()).filter(|p|*p>=1024).ok_or_else(||error("only exact 127.0.0.1:1024..65535 listen grants are supported"))?;
                                    if addr != format!("127.0.0.1:{port}") || !m.ports.insert(port)
                                    {
                                        return Err(error(
                                            "duplicate or noncanonical listen grant",
                                        ));
                                    }
                                }
                            }
                            "network_bearer" => m.bearer = boolean(v, k)?,
                            "network_tls" => m.tls = boolean(v, k)?,
                            "network_hydrate" => m.hydration = boolean(v, k)?,
                            "network_users" => m.users = boolean(v, k)?,
                            "database_memory" => m.db = boolean(v, k)?,
                            "database_redis" => {
                                let name = v
                                    .as_str()
                                    .filter(|n| tern_compiler::effects::valid_store(n))
                                    .ok_or_else(|| {
                                        error("database_redis must be one logical ASCII namespace")
                                    })?;
                                m.redis = Some(name.to_owned());
                            }
                            "database_mariadb" => {
                                let name=v.as_str().filter(|n|tern_compiler::effects::valid_store(n)&&n.len()<=63).ok_or_else(||error("database_mariadb must be one logical ASCII database name"))?;
                                m.maria = Some(name.to_owned());
                            }
                            "database_postgres_write" => m.pg_write = boolean(v, k)?,
                            "database_mariadb_write" => m.maria_write = boolean(v, k)?,
                            "database_mongodb_delete" => m.mongo_delete = boolean(v, k)?,
                            "database_mongodb_write" => m.mongo_write = boolean(v, k)?,
                            "database_firestore_cloud_delete" => {
                                m.firestore_cloud_delete = boolean(v, k)?
                            }
                            "database_firestore_cloud_http_read" => {
                                m.firestore_cloud_http_read = boolean(v, k)?
                            }
                            "database_firestore_cloud_write" => {
                                m.firestore_cloud_write = boolean(v, k)?
                            }
                            "database_firestore_cloud" => {
                                let name=v.as_str().filter(|n|tern_compiler::effects::valid_cloud_project(n)).ok_or_else(||error("database_firestore_cloud must be non-demo lowercase project ID"))?;
                                m.firestore_cloud = Some(name.to_owned());
                            }
                            "database_firestore_cloud_auth" => {
                                let mode=v.as_str().filter(|n|tern_compiler::effects::valid_firestore_auth(n)).ok_or_else(||error("database_firestore_cloud_auth must be firebase_id or iam_oauth"))?;
                                m.firestore_cloud_auth = Some(mode.to_owned());
                            }
                            "database_firestore_emulator_delete" => {
                                m.firestore_delete = boolean(v, k)?
                            }
                            "database_firestore_emulator_http_read" => {
                                m.firestore_http_read = boolean(v, k)?
                            }
                            "database_firestore_emulator_write" => {
                                m.firestore_write = boolean(v, k)?
                            }
                            "database_firestore_emulator" => {
                                let name=v.as_str().filter(|n|tern_compiler::effects::valid_demo_project(n)).ok_or_else(||error("database_firestore_emulator must be a demo-* lowercase project ID"))?;
                                m.firestore = Some(name.to_owned());
                            }

                            "database_mongodb" => {
                                let name=v.as_str().filter(|n| n.len()<=63 && tern_compiler::effects::valid_store(n) && !matches!(*n,"admin"|"local"|"config")).ok_or_else(||error("database_mongodb must be a logical non-system ASCII database name"))?;
                                m.mongo = Some(name.to_owned());
                            }
                            "database_postgres" => {
                                let name=v.as_str().filter(|n|tern_compiler::effects::valid_store(n)&&n.len()<=63).ok_or_else(||error("database_postgres must be one logical ASCII database name"))?;
                                m.pg = Some(name.to_owned());
                            }
                            "database_store" => {
                                let name=v.as_str().filter(|n|tern_compiler::effects::valid_store(n)).ok_or_else(||error("database_store must be a single logical ASCII store name"))?;
                                m.store = Some(name.to_owned());
                            }
                            "api_contracts" => {
                                let entries = table(v, "api_contracts")?;
                                if entries.is_empty() || entries.len() > 16 {
                                    return Err(error("api_contracts requires 1..16 named grants"));
                                }
                                for (name, v) in entries {
                                    let t = table(v, name)?;
                                    if !tern_compiler::effects::valid_store(name) || t.len() != 2 {
                                        return Err(error(
                                            "API grant requires logical name, contract, endpoint",
                                        ));
                                    }
                                    let file=t.get("contract").and_then(Value::as_str).filter(|s|s.len()<=128&&s.ends_with(".json")&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))&&!s.starts_with('.')).ok_or_else(||error("API contract must be a simple project-local JSON filename"))?;
                                    let endpoint = t
                                        .get("endpoint")
                                        .and_then(Value::as_integer)
                                        .filter(|n| (0..64).contains(n))
                                        .ok_or_else(|| error("API endpoint index must be 0..63"))?
                                        as usize;
                                    m.api_contracts.insert(
                                        name.clone(),
                                        ApiGrant {
                                            file: file.into(),
                                            endpoint,
                                        },
                                    );
                                }
                            }
                            "ui_dom" => m.ui = boolean(v, k)?,
                            "task_schedule" => m.task = boolean(v, k)?,
                            "process_args" => m.process_args = boolean(v, k)?,
                            "stdin_read" => m.stdin_read = boolean(v, k)?,
                            "filesystem_read" => {
                                let entries = v.as_array().ok_or_else(|| {
                                    error("filesystem_read must be a basename array")
                                })?;
                                if entries.len() > 16 {
                                    return Err(error("at most 16 file read grants"));
                                }
                                for val in entries {
                                    let name = val
                                        .as_str()
                                        .filter(|name| {
                                            tern_compiler::effects::valid_file_name(name)
                                        })
                                        .ok_or_else(|| {
                                            error("file read grant must be ASCII basename")
                                        })?;
                                    if !m.read_files.insert(name.to_owned()) {
                                        return Err(error("duplicate file read grant"));
                                    }
                                }
                            }
                            "network_connect" | "filesystem_write" | "environment" => {
                                if !v.as_array().is_some_and(Vec::is_empty) {
                                    return Err(error(format!(
                                        "{k} is not implemented; only [] allowed"
                                    )));
                                }
                            }
                            "process" | "ffi" => {
                                if boolean(v, k)? {
                                    return Err(error(format!("{k} is unsupported")));
                                }
                            }
                            _ => return Err(error(format!("unknown permission {k}"))),
                        }
                    }
                }
                _ => return Err(error(format!("unsupported manifest section {k}"))),
            }
        }
        Ok(m)
    }
    pub fn load(entry: &Path) -> Res<Self> {
        let entry = fs::canonicalize(entry).map_err(|e| error(e.to_string()))?;
        let parent = entry
            .parent()
            .ok_or_else(|| error("missing project root"))?;
        let path = parent.join("ternscript.toml");
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(error(e.to_string())),
            Ok(m) if !m.is_file() || m.file_type().is_symlink() => {
                return Err(error("manifest must be a regular project file"))
            }
            Ok(m) if m.len() > 65536 => return Err(error("manifest exceeds 64 KiB")),
            Ok(_) => {}
        }
        let src = fs::read_to_string(path).map_err(|e| error(e.to_string()))?;
        Self::parse(&src)
    }
    pub fn verify(&self, r: &Report) -> Res<()> {
        if r.process_args() && !self.process_args {
            return Err(error(
                "std.io argument access requires permissions.process_args=true",
            ));
        }
        if r.stdin_read() && !self.stdin_read {
            return Err(error(
                "std.io stdin access requires permissions.stdin_read=true",
            ));
        }
        if r.fs_read() && (r.read_files.is_empty() || !r.read_files.is_subset(&self.read_files)) {
            return Err(error(
                "std.fs requires matching literal permissions.filesystem_read grants",
            ));
        }
        if r.task() && !self.task {
            return Err(error(
                "async tasks require manifest permissions.task_schedule = true",
            ));
        }
        if r.http() && self.ports.is_empty() {
            return Err(error(
                "std.http requires manifest permissions.network_listen",
            ));
        }
        if r.hydration && !self.hydration {
            return Err(error(
                "GET_HYDRATE requires permissions.network_hydrate=true",
            ));
        }
        if r.scoped_users && !self.users {
            return Err(error(
                "scoped user listener requires permissions.network_users=true",
            ));
        }
        if r.tls() && !self.tls {
            return Err(error("TLS listener requires permissions.network_tls=true"));
        }
        if r.auth() && !self.bearer {
            return Err(error(
                "authenticated listener requires permissions.network_bearer=true",
            ));
        }
        for p in &r.http_static_ports {
            if !u16::try_from(*p)
                .ok()
                .is_some_and(|p| self.ports.contains(&p))
            {
                return Err(error(format!(
                    "port {p} is not declared in permissions.network_listen"
                )));
            }
        }
        if r.firestore_cloud_delete() && !self.firestore_cloud_delete {
            return Err(error(
                "Database delete requires permissions.database_firestore_cloud_delete=true",
            ));
        }
        if r.firestore_cloud() && r.http() && !self.firestore_cloud_http_read {
            return Err(error("Firestore cloud authenticated HTTP requires permissions.database_firestore_cloud_http_read=true"));
        }
        if r.firestore_cloud_write() && !self.firestore_cloud_write {
            return Err(error(
                "Firestore cloud insert requires permissions.database_firestore_cloud_write=true",
            ));
        }
        if r.firestore_cloud()
            && (!self.firestore_cloud.as_ref().is_some_and(|name| {
                r.firestore_cloud_names.len() == 1 && r.firestore_cloud_names.contains(name)
            }) || !self.firestore_cloud_auth.as_ref().is_some_and(|mode| {
                r.firestore_cloud_modes.len() == 1 && r.firestore_cloud_modes.contains(mode)
            }))
        {
            return Err(error("Firestore cloud requires literal cloud_open matching project and auth-mode manifest permissions"));
        }
        if r.firestore() && r.http() && !self.firestore_http_read {
            return Err(error("Firestore authenticated HTTP requires permissions.database_firestore_emulator_http_read=true"));
        }
        if r.firestore_delete() && !self.firestore_delete {
            return Err(error(
                "Database delete requires permissions.database_firestore_emulator_delete=true",
            ));
        }
        if r.firestore_write() && !self.firestore_write {
            return Err(error("Firestore emulator insert requires permissions.database_firestore_emulator_write=true"));
        }
        if r.firestore()
            && !self.firestore.as_ref().is_some_and(|name| {
                r.firestore_names.len() == 1 && r.firestore_names.contains(name)
            })
        {
            return Err(error("Firestore emulator requires literal firestore_open matching permissions.database_firestore_emulator"));
        }
        if r.mongo_delete() && !self.mongo_delete {
            return Err(error(
                "Database delete requires permissions.database_mongodb_delete=true",
            ));
        }
        if r.mongo_write() && !self.mongo_write {
            return Err(error(
                "MongoDB insert requires permissions.database_mongodb_write=true",
            ));
        }
        if r.mongo()
            && !self
                .mongo
                .as_ref()
                .is_some_and(|name| r.mongo_names.len() == 1 && r.mongo_names.contains(name))
        {
            return Err(error(
                "MongoDB requires literal mongo_open matching permissions.database_mongodb",
            ));
        }
        if r.maria_write() && !self.maria_write {
            return Err(error(
                "MariaDB command requires permissions.database_mariadb_write=true",
            ));
        }
        if r.maria()
            && !self
                .maria
                .as_ref()
                .is_some_and(|name| r.maria_names.len() == 1 && r.maria_names.contains(name))
        {
            return Err(error(
                "MariaDB requires literal maria_open matching permissions.database_mariadb",
            ));
        }
        if r.redis()
            && !self
                .redis
                .as_ref()
                .is_some_and(|name| r.redis_names.len() == 1 && r.redis_names.contains(name))
        {
            return Err(error(
                "Redis requires literal redis_open matching permissions.database_redis",
            ));
        }
        if r.pg_write() && !self.pg_write {
            return Err(error(
                "PostgreSQL command requires permissions.database_postgres_write=true",
            ));
        }
        if r.pg()
            && !self
                .pg
                .as_ref()
                .is_some_and(|name| r.pg_names.len() == 1 && r.pg_names.contains(name))
        {
            return Err(error(
                "PostgreSQL requires literal pg_open matching permissions.database_postgres",
            ));
        }
        if r.db() && !self.db && self.store.is_none() {
            return Err(error(
                "std.db requires manifest permissions.database_memory or database_store",
            ));
        }
        if r.store()
            && !self
                .store
                .as_ref()
                .is_some_and(|name| r.store_names.len() == 1 && r.store_names.contains(name))
        {
            return Err(error("persistent SQL requires one matching literal open_store and permissions.database_store"));
        }
        if r.db() && !r.store() && !self.db {
            return Err(error("memory SQL requires permissions.database_memory=true; persistent calls need explicit open_store"));
        }
        if r.api() && self.api_contracts.is_empty() {
            return Err(error(
                "std.api requires named permissions.api_contracts grants",
            ));
        }
        if r.ui() && !self.ui {
            return Err(error("std.ui requires manifest permissions.ui_dom = true"));
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowed() {
        let m = Manifest::parse(
            "[permissions]\nnetwork_listen = [\"127.0.0.1:8088\"]\ndatabase_memory=true\n",
        )
        .unwrap();
        assert!(m.ports.contains(&8088) && m.db && !m.ui);
    }
    #[test]
    fn store_grants_exact_name() {
        let m = Manifest::parse("[permissions]\ndatabase_store=\"ledger-1\"").unwrap();
        assert_eq!(m.store.as_deref(), Some("ledger-1"));
        for text in ["../bad", "/tmp/x", "x.db", "_hidden", ""] {
            assert!(Manifest::parse(&format!("[permissions]\ndatabase_store=\"{text}\"")).is_err());
        }
    }
    #[test]
    fn denied_unknown() {
        for text in [
            "[permissions]\nnetowrk_listen=[]",
            "[permissions]\nffi=true",
            "[permissions]\nfilesystem_read=[\"/\"]",
            "[permissions]\nnetwork_listen=[\"0.0.0.0:8088\"]",
            "[permissions]\nnetwork_listen=[\"127.0.0.1:80\"]",
            "[permissions]\nnetwork_listen=[\"127.0.0.1:08088\"]",
            "[permissions]\nui_dom=true\nui_dom=false",
        ] {
            assert!(Manifest::parse(text).is_err(), "{text}");
        }
    }
}
