# Port status

Source tree: `vscode/src` (TypeScript). Target tree: `crates/base/src/common` (Rust).

Every ported module keeps the original behavior and has unit tests. Files are committed one at a
time. All Microsoft telemetry code is excluded by policy; nothing from the telemetry services is
ported.

## Ported (src/vs/base/common)

| TypeScript | Rust |
| --- | --- |
| arrays.ts | arrays.rs |
| arraysFind.ts | arrays_find.rs |
| assert.ts | assert.rs |
| buffer.ts | buffer.rs (stream helpers follow with stream.ts) |
| cache.ts | cache.rs (`Cache` class omitted, see differences) |
| cancellation.ts | cancellation.rs |
| charCode.ts | char_code.rs |
| collections.ts | collections.rs |
| comparers.ts | comparers.rs |
| equals.ts | equals.rs |
| errors.ts | errors.rs |
| event.ts | event.rs (core, timers, relay, multiplexer, buffer, chain, async emitter, promise and raw emitter bridges) |
| extpath.ts | extpath.rs |
| functional.ts | functional.rs |
| hash.ts | hash.rs |
| idGenerator.ts | id_generator.rs |
| iterator.ts | iterator.rs |
| layout.ts | layout.rs |
| lazy.ts | lazy.rs |
| lifecycle.ts | lifecycle.rs |
| linkedList.ts | linked_list.rs |
| linkedText.ts | linked_text.rs |
| map.ts | map.rs |
| marshallingIds.ts | marshalling_ids.rs |
| mime.ts | mime.rs |
| navigator.ts | navigator.rs |
| network.ts | network.rs |
| numbers.ts | numbers.rs |
| objects.ts | objects.rs |
| path.ts | path.rs |
| platform.ts | platform.rs |
| ports.ts | ports.rs |
| prefixTree.ts | prefix_tree.rs |
| range.ts | range.rs |
| resources.ts | resources.rs |
| search.ts | search.rs |
| sequence.ts | sequence.rs |
| severity.ts | severity.rs |
| stopwatch.ts | stopwatch.rs |
| strings.ts | strings.rs |
| tfIdf.ts | tf_idf.rs |
| uint.ts | uint.rs |
| uri.ts | uri.rs |
| uuid.ts | uuid.rs |

## Known differences from TypeScript

- Timers in `debounce`, `throttle` and `buffer` run on background threads.
- `Intl.Collator` is replaced by a deterministic natural comparison with Latin accent folding.
- `Lazy` panic text is stored instead of the original error object.
- `LinkedList::unshift` and `push` return handles; use `remove` to remove entries.
- `path.rs` argument type checks are not ported, and indices count Unicode scalar values instead of UTF-16 code units. Current directories come from the process environment.
- `uri.rs` constructors that throw in TypeScript return `Result<URI, UriError>`. `UriChange` uses `Some("")` to clear a component, and `URI::revive` takes serialized `UriState` only. The runtime type guards `isUri` and `isUriComponents` and the `UriDto` mapped type are not ported.
- `equals.rs` structural and JSON helpers operate on `JsonValue` instead of arbitrary values, because Rust has no object reflection.
- `event.rs` `to_promise` returns an `EventPromise` future instead of a cancelable promise. `from_node_event_emitter` and `from_dom_event_emitter` use the `NodeEventEmitter` and `DomEventEmitter` traits, and the map callback takes no arguments. `chain` uses the typed `ChainableSynthesis` builder. `split` returns two events of the same value type. The observable bridge helpers (`fromObservable`, `fromObservableLight`) are not ported until the observable module lands.
- `map.rs` `NKeyMap` debug output sorts keys so it is deterministic.
- `objects.rs` helpers operate on `JsonValue`. Values cannot be cyclic, so circular handling is not reachable and `deep_freeze` returns a copy.
- `iterator.rs` uses Rust iterators. The JavaScript runtime type check and async iterable helpers are not ported.
- `cache.rs` omits the `Cache` class because Rust futures are single use; `WeakCachedFunction` uses a regular map because the standard library has no weak keyed map.
- `mime.rs` `normalize_mime_type` returns `Option<String>` with the `strict` flag as a boolean.
- `prefix_tree.rs` uses `HashMap` children, so node, entry and value order is unspecified. Keys use `&[&str]` segments.
- `tf_idf.rs` replaces the Unicode property regular expressions with a hand written character scanner.
- `numbers.rs`, `ports.rs`, `range.rs`, `layout.rs`, `severity.rs`, `id_generator.rs`, `uint.rs`, `search.rs`, `linked_text.rs`, `navigator.rs`, `arrays_find.rs`, `cache.rs` are ported with tests.

## Next files in src/vs/base/common

The full tree has 11754 TypeScript files. The port proceeds file by file, starting with the base
layer and then platform, editor, workbench, code, server and sessions.

- event.ts remainder: EventBufferer, DebounceEmitter, MicrotaskEmitter, leak warning helpers, observable bridges
- observable.ts (the file imports observableInternal, which needs its own folder port)
- Remaining base/common modules, for example async.ts, types.ts, normalization.ts,
  ternarySearchTree.ts, filters.ts, fuzzyScorer.ts, glob.ts, json.ts, color.ts, stream.ts,
  keyCodes.ts, labels.ts, paging.ts, validation.ts, date.ts, htmlContent.ts
