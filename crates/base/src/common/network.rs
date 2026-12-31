// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/network.ts.
//!
//! The browser URI providers use boxed futures instead of promises, and the global
//! `_VSCODE_FILE_ROOT` becomes the `VSCODE_FILE_ROOT` environment variable.

use std::collections::HashMap;
use std::future::Future;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};

use crate::common::errors::{error_object, on_unexpected_external_error, panic_message};
use crate::common::lifecycle::{to_disposable, Disposable, DisposableHandle};
use crate::common::strings::{equals_ignore_case, starts_with_ignore_case};
use crate::common::uri::{encode_uri_component, URI, UriChange, UriComponents};
use crate::common::{path, platform};

/// URI schemes used by the workbench.
pub mod schemas {
    /// Scheme for models that exist in memory only.
    pub const IN_MEMORY: &str = "inmemory";
    /// Scheme for setting files.
    pub const VSCODE: &str = "vscode";
    /// Scheme for internal private files.
    pub const INTERNAL: &str = "private";
    /// Scheme of a walk-through document.
    pub const WALK_THROUGH: &str = "walkThrough";
    /// Scheme of an embedded code snippet.
    pub const WALK_THROUGH_SNIPPET: &str = "walkThroughSnippet";
    pub const VSCODE_ONBOARDING_SAMPLE: &str = "vscode-onboarding-sample";
    pub const HTTP: &str = "http";
    pub const HTTPS: &str = "https";
    pub const FILE: &str = "file";
    pub const MAILTO: &str = "mailto";
    pub const UNTITLED: &str = "untitled";
    pub const DATA: &str = "data";
    pub const COMMAND: &str = "command";
    pub const VSCODE_REMOTE: &str = "vscode-remote";
    pub const VSCODE_REMOTE_RESOURCE: &str = "vscode-remote-resource";
    pub const VSCODE_MANAGED_REMOTE_RESOURCE: &str = "vscode-managed-remote-resource";
    pub const VSCODE_USER_DATA: &str = "vscode-userdata";
    pub const VSCODE_CUSTOM_EDITOR: &str = "vscode-custom-editor";
    pub const VSCODE_WINDOW_CANVAS: &str = "vscode-window-canvas";
    pub const VSCODE_NOTEBOOK_CELL: &str = "vscode-notebook-cell";
    pub const VSCODE_NOTEBOOK_CELL_METADATA: &str = "vscode-notebook-cell-metadata";
    pub const VSCODE_NOTEBOOK_CELL_METADATA_DIFF: &str = "vscode-notebook-cell-metadata-diff";
    pub const VSCODE_NOTEBOOK_CELL_OUTPUT: &str = "vscode-notebook-cell-output";
    pub const VSCODE_NOTEBOOK_CELL_OUTPUT_DIFF: &str = "vscode-notebook-cell-output-diff";
    pub const VSCODE_NOTEBOOK_METADATA: &str = "vscode-notebook-metadata";
    pub const VSCODE_INTERACTIVE_INPUT: &str = "vscode-interactive-input";
    pub const VSCODE_SETTINGS: &str = "vscode-settings";
    /// Scheme used for the settings files of named layouts.
    pub const VSCODE_LAYOUT_SETTINGS: &str = "vscode-layout-settings";
    pub const VSCODE_WORKSPACE_TRUST: &str = "vscode-workspace-trust";
    pub const VSCODE_TERMINAL: &str = "vscode-terminal";
    /// Scheme used for the image carousel editor.
    pub const VSCODE_IMAGE_CAROUSEL: &str = "vscode-image-carousel";
    /// Scheme used for code blocks in chat.
    pub const VSCODE_CHAT_CODE_BLOCK: &str = "vscode-chat-code-block";
    /// Scheme used for the left side of code compare blocks in chat.
    pub const VSCODE_CHAT_CODE_COMPARE_BLOCK: &str = "vscode-chat-code-compare-block";
    /// Scheme used for the chat input editor.
    pub const VSCODE_CHAT_EDITOR: &str = "vscode-chat-editor";
    /// Scheme used for the chat input part.
    pub const VSCODE_CHAT_INPUT: &str = "chatSessionInput";
    /// Scheme used for the Agents window new session composer input.
    pub const SESSIONS_CHAT_INPUT: &str = "sessions-chat";
    /// Scheme used for local chat session content.
    pub const VSCODE_LOCAL_CHAT_SESSION: &str = "vscode-chat-session";
    /// Scheme used for read-only resources owned by a chat response or attachment.
    pub const VSCODE_CHAT_RESPONSE_RESOURCE: &str = "vscode-chat-response-resource";
    /// Scheme used for Agent Host terminal channels.
    pub const AGENT_HOST_TERMINAL: &str = "ahp-terminal";
    /// Scheme used for subscription backed Agent Host terminal output editors.
    pub const VSCODE_CHAT_TERMINAL_OUTPUT: &str = "vscode-chat-terminal-output";
    /// Scheme used for webviews that are not linked to a resource.
    pub const WEBVIEW_PANEL: &str = "webview-panel";
    /// Scheme used for loading the wrapper html and script in webviews.
    pub const VSCODE_WEBVIEW: &str = "vscode-webview";
    /// Scheme used for integrated browser tabs.
    pub const VSCODE_BROWSER: &str = "vscode-browser";
    /// Scheme used for extension pages.
    pub const EXTENSION: &str = "extension";
    /// Scheme that replaces `file` to load files through the custom protocol handler.
    pub const VSCODE_FILE_RESOURCE: &str = "vscode-file";
    /// Scheme used for temporary resources.
    pub const TMP: &str = "tmp";
    /// Scheme used for Live Share.
    pub const VSLS: &str = "vsls";
    /// Scheme used by the built in git extension for resources at a revision.
    pub const GIT: &str = "git";
    /// Scheme used for the source control commit input text document.
    pub const VSCODE_SOURCE_CONTROL: &str = "vscode-scm";
    /// Scheme used for the input box for creating comments.
    pub const COMMENTS_INPUT: &str = "comment";
    /// Scheme used for special rendering of settings in the release notes.
    pub const CODE_SETTING: &str = "code-setting";
    /// Scheme used for output panel resources.
    pub const OUTPUT_CHANNEL: &str = "output";
    /// Scheme used for the accessible view.
    pub const ACCESSIBLE_VIEW: &str = "accessible-view";
    /// Scheme used for snapshots of chat edits.
    pub const CHAT_EDITING_SNAPSHOT_SCHEME: &str = "chat-editing-snapshot-text-model";
    pub const CHAT_EDITING_MODEL: &str = "chat-editing-text-model";
    /// Scheme used for rendering multidiffs in agent sessions.
    pub const COPILOT_PR: &str = "copilot-pr";
}

/// A value that can be checked against a scheme name: either a [`URI`] or a string.
pub trait SchemeTarget {
    /// Returns true when the target uses the scheme.
    fn matches_scheme(&self, scheme: &str) -> bool;
}

impl SchemeTarget for URI {
    fn matches_scheme(&self, scheme: &str) -> bool {
        equals_ignore_case(&self.scheme, scheme)
    }
}

impl SchemeTarget for str {
    fn matches_scheme(&self, scheme: &str) -> bool {
        starts_with_ignore_case(self, &format!("{}:", scheme))
    }
}

impl SchemeTarget for String {
    fn matches_scheme(&self, scheme: &str) -> bool {
        self.as_str().matches_scheme(scheme)
    }
}

/// Returns true when the target URI or string uses the scheme. Scheme names compare case
/// insensitive.
pub fn matches_scheme<T: SchemeTarget + ?Sized>(target: &T, scheme: &str) -> bool {
    target.matches_scheme(scheme)
}

/// Returns true when the target matches at least one of the schemes.
pub fn matches_some_scheme<T: SchemeTarget + ?Sized>(target: &T, schemes: &[&str]) -> bool {
    schemes.iter().any(|scheme| matches_scheme(target, scheme))
}

pub const CONNECTION_TOKEN_COOKIE_NAME: &str = "vscode-tkn";
pub const CONNECTION_TOKEN_QUERY_NAME: &str = "tkn";

/// Input for [`get_server_product_segment`], corresponds to `{ quality?: string; commit?: string }`.
#[derive(Debug, Clone, Default)]
pub struct ServerProduct {
    pub quality: Option<String>,
    pub commit: Option<String>,
}

/// Returns the product segment used in server paths, for example `oss-dev`.
pub fn get_server_product_segment(product: &ServerProduct) -> String {
    format!(
        "{}-{}",
        product.quality.as_deref().unwrap_or("oss"),
        product.commit.as_deref().unwrap_or("dev")
    )
}

type UriDelegate = Arc<dyn Fn(&URI) -> URI + Send + Sync>;

struct RemoteAuthoritiesState {
    hosts: HashMap<String, String>,
    ports: HashMap<String, u16>,
    connection_tokens: HashMap<String, String>,
    preferred_web_schema: String,
    delegate: Option<UriDelegate>,
    server_root_path: String,
}

impl Default for RemoteAuthoritiesState {
    fn default() -> Self {
        Self {
            hosts: HashMap::new(),
            ports: HashMap::new(),
            connection_tokens: HashMap::new(),
            preferred_web_schema: "http".to_string(),
            delegate: None,
            server_root_path: "/".to_string(),
        }
    }
}

/// Rewrites remote resource URIs to web or resource URIs. Mirrors `RemoteAuthoritiesImpl`.
pub struct RemoteAuthorities {
    state: Mutex<RemoteAuthoritiesState>,
}

impl Default for RemoteAuthorities {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoteAuthorities {
    /// Creates an authority table without hosts, ports or tokens.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(RemoteAuthoritiesState::default()),
        }
    }

    /// Sets the preferred scheme for web URIs, either `http` or `https`.
    ///
    /// Panics for any other scheme.
    pub fn set_preferred_web_schema(&self, schema: &str) {
        assert!(
            schema == "http" || schema == "https",
            "preferred web schema must be http or https"
        );
        self.state.lock().unwrap().preferred_web_schema = schema.to_string();
    }

    /// Sets a custom rewrite function. Errors it throws are reported and the input URI is used.
    pub fn set_delegate(&self, delegate: Option<UriDelegate>) {
        self.state.lock().unwrap().delegate = delegate;
    }

    /// Sets the server root path from the product segment and the base path.
    pub fn set_server_root_path(&self, product: &ServerProduct, server_base_path: Option<&str>) {
        let segment = get_server_product_segment(product);
        let joined = path::posix::join([server_base_path.unwrap_or("/"), segment.as_str()]);
        self.state.lock().unwrap().server_root_path = joined;
    }

    /// Returns the server root path.
    pub fn get_server_root_path(&self) -> String {
        self.state.lock().unwrap().server_root_path.clone()
    }

    fn remote_resources_path(state: &RemoteAuthoritiesState) -> String {
        path::posix::join([state.server_root_path.as_str(), schemas::VSCODE_REMOTE_RESOURCE])
    }

    /// Sets the host and port for an authority.
    pub fn set(&self, authority: &str, host: &str, port: u16) {
        let mut state = self.state.lock().unwrap();
        state.hosts.insert(authority.to_string(), host.to_string());
        state.ports.insert(authority.to_string(), port);
    }

    /// Sets the connection token for an authority.
    pub fn set_connection_token(&self, authority: &str, connection_token: &str) {
        self.state
            .lock()
            .unwrap()
            .connection_tokens
            .insert(authority.to_string(), connection_token.to_string());
    }

    /// Returns the preferred scheme for web URIs.
    pub fn get_preferred_web_schema(&self) -> String {
        self.state.lock().unwrap().preferred_web_schema.clone()
    }

    /// Rewrites a URI. A delegate takes precedence. Without a delegate the result points to the
    /// remote resource path with the original path and optional connection token in the query.
    pub fn rewrite(&self, uri: &URI) -> URI {
        let delegate = self.state.lock().unwrap().delegate.clone();
        if let Some(delegate) = delegate {
            return match catch_unwind(AssertUnwindSafe(|| delegate(uri))) {
                Ok(rewritten) => rewritten,
                Err(payload) => {
                    on_unexpected_external_error(error_object(panic_message(payload)));
                    uri.clone()
                }
            };
        }

        let state = self.state.lock().unwrap();
        let authority = &uri.authority;
        let mut host = state.hosts.get(authority).cloned();
        if let Some(current) = &host {
            if current.contains(':') && !current.contains('[') {
                host = Some(format!("[{}]", current));
            }
        }
        let port = state.ports.get(authority).copied();
        let connection_token = state.connection_tokens.get(authority);
        let mut query = format!("path={}", encode_uri_component(&uri.path));
        if let Some(connection_token) = connection_token {
            query.push_str(&format!(
                "&{}={}",
                CONNECTION_TOKEN_QUERY_NAME,
                encode_uri_component(connection_token)
            ));
        }
        let scheme = if platform::is_web() {
            state.preferred_web_schema.clone()
        } else {
            schemas::VSCODE_REMOTE_RESOURCE.to_string()
        };
        let authority_text = format!(
            "{}:{}",
            host.as_deref().unwrap_or("undefined"),
            port.map(|value| value.to_string())
                .unwrap_or_else(|| "undefined".to_string())
        );
        let rewritten = URI::from(
            &UriComponents {
                scheme,
                authority: Some(authority_text),
                path: Some(Self::remote_resources_path(&state)),
                query: Some(query),
                fragment: None,
            },
            false,
        );
        rewritten.unwrap_or_else(|_| uri.clone())
    }
}

fn global_remote_authorities() -> &'static RemoteAuthorities {
    static REMOTE_AUTHORITIES: OnceLock<RemoteAuthorities> = OnceLock::new();
    REMOTE_AUTHORITIES.get_or_init(RemoteAuthorities::new)
}

/// Global remote authorities instance, the port of `RemoteAuthorities`.
pub fn remote_authorities() -> &'static RemoteAuthorities {
    global_remote_authorities()
}

pub const BUILTIN_EXTENSIONS_PATH: &str = "vs/../../extensions";
pub const NODE_MODULES_PATH: &str = "vs/../../node_modules";
pub const NODE_MODULES_ASAR_PATH: &str = "vs/../../node_modules.asar";
pub const NODE_MODULES_ASAR_UNPACKED_PATH: &str = "vs/../../node_modules.asar.unpacked";

pub const AGENTS_AUTHORITY: &str = "agents";
pub const VSCODE_AUTHORITY: &str = "vscode-app";

/// A resolved URI reference with a cleanup operation, mirrors `IReference<URI>`.
pub struct UriReference {
    pub object: URI,
    pub disposable: DisposableHandle,
}

impl Disposable for UriReference {
    fn dispose(&self) {
        self.disposable.dispose();
    }
}

/// Transport for browser resources of a filesystem scheme.
pub trait BrowserUriProvider: Send + Sync {
    /// Converts a URI for browser use. Returns `None` when the default handling applies.
    fn uri_to_browser_uri(&self, _uri: &URI) -> Option<URI> {
        None
    }

    /// Returns true when resolving would have to read the resource.
    fn resolving_reads(&self, _uri: &URI) -> bool {
        false
    }

    /// Resolves a URI to a reference, for example a scoped object URL.
    fn resolve(&self, _uri: &URI) -> Option<Pin<Box<dyn Future<Output = UriReference> + Send>>> {
        None
    }
}

type Providers = Arc<Mutex<HashMap<String, Arc<dyn BrowserUriProvider>>>>;

/// Resolves file and browser URIs. Mirrors `FileAccessImpl`.
pub struct FileAccess {
    providers: Providers,
}

impl Default for FileAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl FileAccess {
    /// Creates a file access helper without browser URI providers.
    pub fn new() -> Self {
        Self {
            providers: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Registers a browser resource transport for a filesystem scheme. Returns an error when the
    /// scheme already has a provider. Dispose the returned handle to remove the provider.
    pub fn register_browser_uri_provider(
        &self,
        scheme: &str,
        provider: Arc<dyn BrowserUriProvider>,
    ) -> Result<DisposableHandle, String> {
        {
            let mut providers = self.providers.lock().unwrap();
            if providers.contains_key(scheme) {
                return Err(format!(
                    "Browser URI provider already registered for {}",
                    scheme
                ));
            }
            providers.insert(scheme.to_string(), provider);
        }
        let providers = self.providers.clone();
        let scheme = scheme.to_string();
        Ok(to_disposable(move || {
            providers.lock().unwrap().remove(&scheme);
        }))
    }

    /// Returns true when resolving the browser URI would read the resource now.
    pub fn resolving_browser_uri_reads(&self, uri: &URI) -> bool {
        let provider = self.providers.lock().unwrap().get(&uri.scheme).cloned();
        provider
            .map(|provider| provider.resolving_reads(uri))
            .unwrap_or(false)
    }

    /// Resolves a URI with the registered provider of its scheme.
    pub fn resolve_browser_uri(
        &self,
        uri: &URI,
    ) -> Option<Pin<Box<dyn Future<Output = UriReference> + Send>>> {
        let provider = self.providers.lock().unwrap().get(&uri.scheme).cloned();
        provider.and_then(|provider| provider.resolve(uri))
    }

    /// Returns a URI for the given resource path to use where the browser loads resources.
    ///
    /// Returns an error when the file root is missing or the path is invalid.
    pub fn as_browser_uri(&self, resource_path: &str) -> Result<URI, String> {
        let uri = self.to_uri(resource_path)?;
        Ok(self.uri_to_browser_uri(&uri))
    }

    /// Converts a URI to a URI for browser loading. Remote URIs are rewritten, native file URIs
    /// become `vscode-file` URIs and registered providers take precedence.
    pub fn uri_to_browser_uri(&self, uri: &URI) -> URI {
        let provider = self.providers.lock().unwrap().get(&uri.scheme).cloned();
        if let Some(provider) = provider {
            if let Some(rewritten) = provider.uri_to_browser_uri(uri) {
                return rewritten;
            }
        }

        if uri.scheme == schemas::VSCODE_REMOTE {
            return remote_authorities().rewrite(uri);
        }

        if uri.scheme == schemas::FILE && platform::is_native() {
            let authority = if uri.authority.is_empty() {
                VSCODE_AUTHORITY.to_string()
            } else {
                uri.authority.clone()
            };
            return uri
                .with(&UriChange {
                    scheme: Some(schemas::VSCODE_FILE_RESOURCE.to_string()),
                    authority: Some(authority),
                    path: None,
                    query: Some(String::new()),
                    fragment: Some(String::new()),
                })
                .unwrap_or_else(|_| uri.clone());
        }

        uri.clone()
    }

    /// Returns a file URI for the given resource path.
    ///
    /// Returns an error when the file root is missing or the path is invalid.
    pub fn as_file_uri(&self, resource_path: &str) -> Result<URI, String> {
        let uri = self.to_uri(resource_path)?;
        Ok(self.uri_to_file_uri(&uri))
    }

    /// Converts a `vscode-file` URI back to a `file` URI. Other URIs are returned unchanged.
    pub fn uri_to_file_uri(&self, uri: &URI) -> URI {
        if uri.scheme == schemas::VSCODE_FILE_RESOURCE {
            let authority = if uri.authority != VSCODE_AUTHORITY {
                uri.authority.clone()
            } else {
                String::new()
            };
            return uri
                .with(&UriChange {
                    scheme: Some(schemas::FILE.to_string()),
                    authority: Some(authority),
                    path: None,
                    query: Some(String::new()),
                    fragment: Some(String::new()),
                })
                .unwrap_or_else(|_| uri.clone());
        }
        uri.clone()
    }

    fn to_uri(&self, uri_or_module: &str) -> Result<URI, String> {
        let root = std::env::var("VSCODE_FILE_ROOT")
            .ok()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "Cannot determine URI for module id!".to_string())?;

        if has_scheme_prefix(&root) {
            let base = URI::parse(&root, true).map_err(|error| error.message)?;
            return URI::join_path(&base, &[uri_or_module]).map_err(|error| error.message);
        }

        let module_path = path::join([root.as_str(), uri_or_module]);
        URI::file(&module_path).map_err(|error| error.message)
    }
}

fn has_scheme_prefix(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_alphanumeric() || first == b'_') {
        return false;
    }
    let mut index = 1;
    while index < bytes.len() {
        let current = bytes[index];
        if current == b':' {
            return value[index..].starts_with("://");
        }
        if !(current.is_ascii_alphanumeric()
            || current == b'_'
            || current == b'+'
            || current == b'.'
            || current == b'-')
        {
            return false;
        }
        index += 1;
    }
    false
}

fn global_file_access() -> &'static FileAccess {
    static FILE_ACCESS: OnceLock<FileAccess> = OnceLock::new();
    FILE_ACCESS.get_or_init(FileAccess::new)
}

/// Global file access helper, the port of `FileAccess`.
pub fn file_access() -> &'static FileAccess {
    global_file_access()
}

pub const CACHE_CONTROL_HEADERS: &[(&str, &str)] = &[("Cache-Control", "no-cache, no-store")];
pub const DOCUMENT_POLICY_HEADERS: &[(&str, &str)] =
    &[("Document-Policy", "include-js-call-stacks-in-crash-reports")];

/// Cross origin isolation helpers, mirrors the `COI` namespace.
pub mod coi {
    use super::*;

    pub const COI_SEARCH_PARAM_NAME: &str = "vscode-coi";
    pub const COOP_AND_COEP: &[(&str, &str)] = &[
        ("Cross-Origin-Opener-Policy", "same-origin"),
        ("Cross-Origin-Embedder-Policy", "require-corp"),
    ];

    fn headers_for(value: &str) -> Option<HashMap<&'static str, &'static str>> {
        match value {
            "1" => Some(HashMap::from([(
                "Cross-Origin-Opener-Policy",
                "same-origin",
            )])),
            "2" => Some(HashMap::from([(
                "Cross-Origin-Embedder-Policy",
                "require-corp",
            )])),
            "3" => Some(COOP_AND_COEP.iter().copied().collect()),
            _ => None,
        }
    }

    fn decode_query_component(value: &str) -> String {
        let bytes = value.as_bytes();
        let mut result = Vec::with_capacity(bytes.len());
        let mut index = 0;
        while index < bytes.len() {
            match bytes[index] {
                b'+' => {
                    result.push(b' ');
                    index += 1;
                }
                b'%' if index + 2 < bytes.len() => {
                    let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
                    match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                        Some(byte) => {
                            result.push(byte);
                            index += 3;
                        }
                        None => {
                            result.push(bytes[index]);
                            index += 1;
                        }
                    }
                }
                byte => {
                    result.push(byte);
                    index += 1;
                }
            }
        }
        String::from_utf8_lossy(&result).into_owned()
    }

    /// Extracts the desired headers from a `vscode-coi` query parameter. Accepts a URL string.
    pub fn get_headers_from_query(url: &str) -> Option<HashMap<&'static str, &'static str>> {
        let query_start = url.find('?')?;
        let rest = &url[query_start + 1..];
        let query = rest.split('#').next().unwrap_or("");
        for pair in query.split('&') {
            let (key, value) = match pair.split_once('=') {
                Some((key, value)) => (key, value),
                None => (pair, ""),
            };
            if decode_query_component(key) == COI_SEARCH_PARAM_NAME {
                let decoded = decode_query_component(value);
                if decoded.is_empty() {
                    return None;
                }
                return headers_for(&decoded);
            }
        }
        None
    }

    /// Adds the `vscode-coi` search parameter for the requested COOP and COEP headers. Does
    /// nothing when `cross_origin_isolated` is false, like the browser check in the original.
    pub fn add_search_param(
        search: &mut HashMap<String, String>,
        coop: bool,
        coep: bool,
        cross_origin_isolated: bool,
    ) {
        if !cross_origin_isolated {
            return;
        }
        let value = if coop && coep {
            "3"
        } else if coep {
            "2"
        } else {
            "1"
        };
        search.insert(COI_SEARCH_PARAM_NAME.to_string(), value.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheme_constants_and_matching() {
        assert_eq!(schemas::VSCODE_REMOTE, "vscode-remote");
        assert_eq!(schemas::VSCODE_CHAT_INPUT, "chatSessionInput");
        assert_eq!(schemas::ACCESSIBLE_VIEW, "accessible-view");
        assert_eq!(CONNECTION_TOKEN_COOKIE_NAME, "vscode-tkn");
        assert_eq!(BUILTIN_EXTENSIONS_PATH, "vs/../../extensions");

        let uri = URI::parse("vscode-remote://authority/path", false).unwrap();
        assert!(matches_scheme(&uri, "vscode-remote"));
        assert!(matches_scheme(&uri, "VSCODE-REMOTE"));
        assert!(!matches_scheme(&uri, "file"));
        assert!(matches_scheme("vscode-remote://x/y", "vscode-remote"));
        assert!(!matches_scheme("http://x/y", "https"));
        assert!(matches_some_scheme(&uri, &["file", "vscode-remote"]));
        assert!(!matches_some_scheme("file:///a", &["http", "https"]));
    }

    #[test]
    fn product_segment_uses_defaults() {
        let product = ServerProduct::default();
        assert_eq!(get_server_product_segment(&product), "oss-dev");
        let product = ServerProduct {
            quality: Some("stable".to_string()),
            commit: Some("abc".to_string()),
        };
        assert_eq!(get_server_product_segment(&product), "stable-abc");
    }

    #[test]
    fn remote_authorities_rewrite() {
        let authorities = RemoteAuthorities::new();
        assert_eq!(authorities.get_preferred_web_schema(), "http");
        authorities.set_preferred_web_schema("https");
        assert_eq!(authorities.get_preferred_web_schema(), "https");

        authorities.set("myhost", "example.com", 8042);
        authorities.set_connection_token("myhost", "secret token");
        let input = URI::parse("vscode-remote://myhost/home/a b", false).unwrap();
        let output = authorities.rewrite(&input);
        assert_eq!(
            output.to_string(false),
            "vscode-remote-resource://example.com:8042/vscode-remote-resource?path%3D%252Fhome%252Fa%2520b%26tkn%3Dsecret%2520token"
        );

        let authorities = RemoteAuthorities::new();
        authorities.set("ipv6", "::1", 80);
        authorities.set_server_root_path(
            &ServerProduct {
                quality: Some("insiders".to_string()),
                commit: Some("c1".to_string()),
            },
            Some("/base"),
        );
        assert_eq!(authorities.get_server_root_path(), "/base/insiders-c1");
        let input = URI::parse("vscode-remote://ipv6/x", false).unwrap();
        let output = authorities.rewrite(&input);
        assert_eq!(
            output.authority, "[::1]:80",
            "IPv6 hosts are wrapped in brackets"
        );
        assert_eq!(output.path, "/base/insiders-c1/vscode-remote-resource");

        let authorities = RemoteAuthorities::new();
        authorities.set_delegate(Some(Arc::new(|uri: &URI| {
            uri.with(&UriChange {
                scheme: Some("custom".to_string()),
                ..UriChange::default()
            })
            .unwrap_or_else(|_| uri.clone())
        })));
        let input = URI::parse("vscode-remote://host/x", false).unwrap();
        assert_eq!(authorities.rewrite(&input).scheme, "custom");

        authorities.set_delegate(Some(Arc::new(|_: &URI| -> URI { panic!("delegate error") })));
        assert_eq!(authorities.rewrite(&input), input);
    }

    #[test]
    fn file_access_converts_browser_and_file_uris() {
        let access = FileAccess::new();
        let file = URI::parse("file:///c:/folder/a.txt?q=1#frag", false).unwrap();
        let browser = access.uri_to_browser_uri(&file);
        if platform::is_native() {
            assert_eq!(browser.scheme, "vscode-file");
            assert_eq!(browser.authority, "vscode-app");
            assert_eq!(browser.path, "/c:/folder/a.txt");
            assert_eq!(browser.query, "");
            assert_eq!(browser.fragment, "");

            let back = access.uri_to_file_uri(&browser);
            assert_eq!(back.scheme, "file");
            assert_eq!(back.authority, "");
            assert_eq!(back.path, "/c:/folder/a.txt");
        }

        let unc = URI::parse("vscode-file://server/share/a.txt?x#y", false).unwrap();
        let converted = access.uri_to_file_uri(&unc);
        assert_eq!(converted.scheme, "file");
        assert_eq!(converted.authority, "server");
        assert_eq!(converted.path, "/share/a.txt");

        let other = URI::parse("https://example.com/a", false).unwrap();
        assert_eq!(access.uri_to_file_uri(&other), other);
    }

    #[test]
    fn file_access_provider_registration() {
        struct Provider;
        impl BrowserUriProvider for Provider {
            fn uri_to_browser_uri(&self, uri: &URI) -> Option<URI> {
                uri.with(&UriChange {
                    scheme: Some("browser".to_string()),
                    ..UriChange::default()
                })
                .ok()
            }

            fn resolving_reads(&self, _uri: &URI) -> bool {
                true
            }
        }

        let access = FileAccess::new();
        let handle = access
            .register_browser_uri_provider("memfs", Arc::new(Provider))
            .unwrap();
        assert!(access
            .register_browser_uri_provider("memfs", Arc::new(Provider))
            .is_err());
        let uri = URI::parse("memfs:///a", false).unwrap();
        assert!(access.resolving_browser_uri_reads(&uri));
        assert_eq!(access.uri_to_browser_uri(&uri).scheme, "browser");
        handle.dispose();
        assert!(!access.resolving_browser_uri_reads(&uri));
        assert_eq!(access.uri_to_browser_uri(&uri), uri);
    }

    #[test]
    fn coi_headers_from_query_and_add_param() {
        let headers = coi::get_headers_from_query("https://example.com/?vscode-coi=3").unwrap();
        assert_eq!(
            headers.get("Cross-Origin-Opener-Policy"),
            Some(&"same-origin")
        );
        assert_eq!(
            headers.get("Cross-Origin-Embedder-Policy"),
            Some(&"require-corp")
        );
        let headers = coi::get_headers_from_query("https://x/?a=b&vscode-coi=1#frag").unwrap();
        assert_eq!(headers.len(), 1);
        assert_eq!(
            headers.get("Cross-Origin-Opener-Policy"),
            Some(&"same-origin")
        );
        assert!(coi::get_headers_from_query("https://x/?vscode-coi=9").is_none());
        assert!(coi::get_headers_from_query("https://x/").is_none());
        assert!(coi::get_headers_from_query("https://x/?vscode-coi=").is_none());

        let mut search = HashMap::new();
        coi::add_search_param(&mut search, true, true, false);
        assert!(search.is_empty());
        coi::add_search_param(&mut search, true, false, true);
        assert_eq!(search.get("vscode-coi").map(String::as_str), Some("1"));
        coi::add_search_param(&mut search, false, true, true);
        assert_eq!(search.get("vscode-coi").map(String::as_str), Some("2"));
        coi::add_search_param(&mut search, true, true, true);
        assert_eq!(search.get("vscode-coi").map(String::as_str), Some("3"));
    }
}
