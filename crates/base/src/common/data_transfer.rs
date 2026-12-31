// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/dataTransfer.ts.
//!
//! The JavaScript version returns promises and stores unmatched values as `unknown`. The Rust
//! port uses boxed future factories and [`JsonValue`] for the `value` field.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::common::arrays::distinct;
use crate::common::equals::JsonValue;
use crate::common::uri::URI;
use crate::common::uuid::generate_uuid;

type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type BoxFutureFn<T> = Arc<dyn Fn() -> BoxFuture<T> + Send + Sync>;

/// A file in a data transfer.
#[derive(Clone)]
pub struct IDataTransferFile {
    pub id: String,
    pub name: String,
    pub uri: Option<URI>,
    data: BoxFutureFn<Vec<u8>>,
}

impl IDataTransferFile {
    /// Reads the file bytes.
    pub fn data(&self) -> BoxFuture<Vec<u8>> {
        (self.data)()
    }
}

impl std::fmt::Debug for IDataTransferFile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IDataTransferFile")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("uri", &self.uri)
            .finish()
    }
}

/// An entry in a data transfer.
#[derive(Clone)]
pub struct IDataTransferItem {
    pub id: Option<String>,
    /// The value of a string item, or `None` for a file item and for deferred strings.
    pub value: Option<JsonValue>,
    as_string: BoxFutureFn<String>,
    file: Option<IDataTransferFile>,
    has_file: bool,
}

impl std::fmt::Debug for IDataTransferItem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IDataTransferItem")
            .field("id", &self.id)
            .field("value", &self.value)
            .finish()
    }
}

impl IDataTransferItem {
    /// Reads the item as a string.
    pub fn as_string(&self) -> BoxFuture<String> {
        (self.as_string)()
    }

    /// Returns the file of a file item.
    pub fn as_file(&self) -> Option<IDataTransferFile> {
        self.file.clone()
    }

    fn is_file(&self) -> bool {
        self.has_file
    }
}

/// Creates an item that holds a string.
pub fn create_string_data_transfer_item(value: &str, id: Option<String>) -> IDataTransferItem {
    let string_value = value.to_string();
    let as_string_value = string_value.clone();
    IDataTransferItem {
        id,
        value: Some(JsonValue::String(string_value)),
        as_string: Arc::new(move || {
            let result = as_string_value.clone();
            Box::pin(async move { result })
        }),
        file: None,
        has_file: false,
    }
}

/// Creates an item that reads its string lazily from the factory.
pub fn create_string_data_transfer_item_lazy(
    as_string: impl Fn() -> BoxFuture<String> + Send + Sync + 'static,
    id: Option<String>,
) -> IDataTransferItem {
    IDataTransferItem {
        id,
        value: None,
        as_string: Arc::new(as_string),
        file: None,
        has_file: false,
    }
}

/// Creates an item that holds a file with a generated id.
pub fn create_file_data_transfer_item(
    file_name: &str,
    uri: Option<URI>,
    data: impl Fn() -> BoxFuture<Vec<u8>> + Send + Sync + 'static,
    id: Option<String>,
) -> IDataTransferItem {
    let file = IDataTransferFile {
        id: generate_uuid(),
        name: file_name.to_string(),
        uri,
        data: Arc::new(data),
    };
    let as_string = Arc::new(|| -> BoxFuture<String> { Box::pin(async { String::new() }) });
    IDataTransferItem {
        id,
        value: None,
        as_string,
        file: Some(file),
        has_file: true,
    }
}

/// Data transfer with several entries per mime type.
#[derive(Debug, Clone, Default)]
pub struct VSDataTransfer {
    entries: Vec<(String, Vec<IDataTransferItem>)>,
}

impl VSDataTransfer {
    /// Creates an empty data transfer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of mime types in the data transfer.
    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// Returns true when the data transfer contains data for the exact mime type.
    pub fn has(&self, mime_type: &str) -> bool {
        let key = normalize_mime_type(mime_type);
        self.entries.iter().any(|(entry_key, _)| *entry_key == key)
    }

    /// Returns true when a mime type matches the pattern. The pattern can contain wildcards such
    /// as `image/*`, and `files` matches any file item.
    pub fn matches(&self, pattern: &str) -> bool {
        let mut mimes: Vec<String> = self.entries.iter().map(|(key, _)| key.clone()).collect();
        if self
            .entries
            .iter()
            .flat_map(|(_, items)| items.iter())
            .any(|item| item.is_file())
        {
            mimes.push("files".to_string());
        }
        matches_mime_type_normalized(&normalize_mime_type(pattern), &mimes)
    }

    /// Returns the first item for the mime type.
    pub fn get(&self, mime_type: &str) -> Option<&IDataTransferItem> {
        let key = normalize_mime_type(mime_type);
        self.entries
            .iter()
            .find(|(entry_key, _)| *entry_key == key)
            .and_then(|(_, items)| items.first())
    }

    /// Adds an entry without replacing existing entries for the mime type.
    pub fn append(&mut self, mime_type: &str, value: IDataTransferItem) {
        let key = normalize_mime_type(mime_type);
        if let Some((_, items)) = self.entries.iter_mut().find(|(entry_key, _)| *entry_key == key)
        {
            items.push(value);
        } else {
            self.entries.push((key, vec![value]));
        }
    }

    /// Replaces all entries for the mime type.
    pub fn replace(&mut self, mime_type: &str, value: IDataTransferItem) {
        let key = normalize_mime_type(mime_type);
        if let Some((_, items)) = self.entries.iter_mut().find(|(entry_key, _)| *entry_key == key)
        {
            *items = vec![value];
        } else {
            self.entries.push((key, vec![value]));
        }
    }

    /// Removes all entries for the mime type.
    pub fn delete(&mut self, mime_type: &str) {
        let key = normalize_mime_type(mime_type);
        self.entries.retain(|(entry_key, _)| *entry_key != key);
    }

    /// Iterates over all `(mime, item)` pairs.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &IDataTransferItem)> {
        self.entries
            .iter()
            .flat_map(|(key, items)| items.iter().map(move |item| (key.as_str(), item)))
    }
}

fn normalize_mime_type(mime_type: &str) -> String {
    mime_type.to_lowercase()
}

/// Matches a mime type against a pattern. Matching is case insensitive.
pub fn matches_mime_type(pattern: &str, mime_types: &[String]) -> bool {
    let normalized_types: Vec<String> = mime_types
        .iter()
        .map(|mime_type| normalize_mime_type(mime_type))
        .collect();
    matches_mime_type_normalized(&normalize_mime_type(pattern), &normalized_types)
}

fn matches_mime_type_normalized(normalized_pattern: &str, normalized_mime_types: &[String]) -> bool {
    if normalized_pattern == "*/*" {
        return !normalized_mime_types.is_empty();
    }

    if normalized_mime_types
        .iter()
        .any(|mime_type| mime_type == normalized_pattern)
    {
        return true;
    }

    // Wildcard such as `image/*`. The type and subtype contain letters only.
    let Some((media_type, subtype)) = normalized_pattern.split_once('/') else {
        return false;
    };
    if media_type.is_empty()
        || !media_type.chars().all(|character| character.is_ascii_alphabetic())
        || subtype.is_empty()
        || subtype.contains('/')
        || !(subtype == "*"
            || subtype
                .chars()
                .all(|character| character.is_ascii_alphabetic()))
    {
        return false;
    }

    if subtype == "*" {
        let prefix = format!("{media_type}/");
        return normalized_mime_types
            .iter()
            .any(|mime_type| mime_type.starts_with(&prefix));
    }

    false
}

/// One entry for a URI list, either plain text or a URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UriListEntry {
    Text(String),
    Uri(URI),
}

impl From<&str> for UriListEntry {
    fn from(value: &str) -> Self {
        UriListEntry::Text(value.to_string())
    }
}

impl From<String> for UriListEntry {
    fn from(value: String) -> Self {
        UriListEntry::Text(value)
    }
}

impl From<URI> for UriListEntry {
    fn from(value: URI) -> Self {
        UriListEntry::Uri(value)
    }
}

impl UriListEntry {
    fn to_list_string(&self) -> String {
        match self {
            UriListEntry::Text(value) => value.clone(),
            UriListEntry::Uri(uri) => uri.to_string(false),
        }
    }
}

/// Helpers for the `text/uri-list` format.
pub struct UriList;

impl UriList {
    /// Joins unique entries with `\r\n`.
    pub fn create(entries: &[UriListEntry]) -> String {
        let values: Vec<String> = entries.iter().map(UriListEntry::to_list_string).collect();
        distinct(&values, |value| value.clone()).join("\r\n")
    }

    /// Splits a URI list into lines.
    pub fn split(value: &str) -> Vec<String> {
        value.split("\r\n").map(|line| line.to_string()).collect()
    }

    /// Splits a URI list and removes comment lines.
    pub fn parse(value: &str) -> Vec<String> {
        Self::split(value)
            .into_iter()
            .filter(|line| !line.starts_with('#'))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_on<T>(mut future: BoxFuture<T>) -> T {
        // Small executor for the ready futures used in the tests.
        use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
        fn raw_waker() -> RawWaker {
            fn no_op(_: *const ()) {}
            fn clone(_: *const ()) -> RawWaker {
                raw_waker()
            }
            static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, no_op, no_op, no_op);
            RawWaker::new(std::ptr::null(), &VTABLE)
        }
        let waker = unsafe { Waker::from_raw(raw_waker()) };
        let mut context = Context::from_waker(&waker);
        loop {
            if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
                return value;
            }
        }
    }

    #[test]
    fn string_and_file_items() {
        let item = create_string_data_transfer_item("hello", Some("id".to_string()));
        assert_eq!(item.id.as_deref(), Some("id"));
        assert_eq!(item.value, Some(JsonValue::String("hello".to_string())));
        assert_eq!(block_on(item.as_string()), "hello");
        assert!(item.as_file().is_none());

        let file_item = create_file_data_transfer_item(
            "test.bin",
            None,
            || Box::pin(async { vec![1, 2, 3] }),
            None,
        );
        assert_eq!(block_on(file_item.as_string()), "");
        assert_eq!(file_item.value, None);
        let file = file_item.as_file().expect("file item");
        assert_eq!(file.name, "test.bin");
        assert!(!file.id.is_empty());
        assert_eq!(block_on(file.data()), vec![1, 2, 3]);

        let lazy = create_string_data_transfer_item_lazy(
            || Box::pin(async { "lazy".to_string() }),
            None,
        );
        assert_eq!(lazy.value, None);
        assert_eq!(block_on(lazy.as_string()), "lazy");
    }

    #[test]
    fn data_transfer_entries() {
        let mut transfer = VSDataTransfer::new();
        assert_eq!(transfer.size(), 0);
        transfer.append("text/plain", create_string_data_transfer_item("a", None));
        transfer.append("TEXT/PLAIN", create_string_data_transfer_item("b", None));
        transfer.append("image/png", create_string_data_transfer_item("png", None));
        assert_eq!(transfer.size(), 2);
        assert!(transfer.has("text/plain"));
        assert!(transfer.has("IMAGE/PNG"));
        assert!(!transfer.has("text/html"));
        assert_eq!(
            transfer.iter().count(),
            3
        );
        let first = transfer.get("text/plain").expect("first item");
        assert_eq!(block_on(first.as_string()), "a");

        let pairs: Vec<(String, String)> = transfer
            .iter()
            .map(|(mime, item)| (mime.to_string(), block_on(item.as_string())))
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("text/plain".to_string(), "a".to_string()),
                ("text/plain".to_string(), "b".to_string()),
                ("image/png".to_string(), "png".to_string()),
            ]
        );

        transfer.replace("text/plain", create_string_data_transfer_item("c", None));
        assert_eq!(block_on(transfer.get("text/plain").unwrap().as_string()), "c");
        transfer.delete("image/png");
        assert!(!transfer.has("image/png"));
        assert_eq!(transfer.size(), 1);
    }

    #[test]
    fn mime_matching() {
        assert!(matches_mime_type("text/plain", &["TEXT/PLAIN".to_string()]));
        assert!(matches_mime_type("*/*", &["text/plain".to_string()]));
        assert!(!matches_mime_type("*/*", &[]));
        assert!(matches_mime_type("image/*", &["image/png".to_string()]));
        assert!(!matches_mime_type("image/*", &["text/plain".to_string()]));
        assert!(!matches_mime_type("image/*", &["images/png".to_string()]));
        assert!(!matches_mime_type("image/png", &[]));
        assert!(!matches_mime_type("bad*", &["bad".to_string()]));

        let mut transfer = VSDataTransfer::new();
        transfer.append("text/plain", create_string_data_transfer_item("a", None));
        assert!(transfer.matches("*/*"));
        assert!(transfer.matches("text/*"));
        assert!(!transfer.matches("image/*"));
        assert!(!transfer.matches("files"));
        transfer.append(
            "application/octet-stream",
            create_file_data_transfer_item("f", None, || Box::pin(async { Vec::new() }), None),
        );
        assert!(transfer.matches("files"));
    }

    #[test]
    fn uri_list_helpers() {
        let entries = vec![
            UriListEntry::from("https://example.com"),
            UriListEntry::from("https://example.com"),
            UriListEntry::from("# comment"),
            UriListEntry::from("file:///tmp/a"),
        ];
        let created = UriList::create(&entries);
        assert_eq!(
            created,
            "https://example.com\r\n# comment\r\nfile:///tmp/a"
        );
        assert_eq!(UriList::split(&created).len(), 3);
        assert_eq!(
            UriList::parse(&created),
            vec!["https://example.com".to_string(), "file:///tmp/a".to_string()]
        );
    }
}
