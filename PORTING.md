# Port status

Source tree: `vscode/src` (TypeScript). Target tree: `crates/base/src/common` (Rust).

Every ported module keeps the original behavior and has unit tests. Files are committed one at a
time. All Microsoft telemetry code is excluded by policy; nothing from the telemetry services is
ported.

## Ported (src/vs/base/common)

| TypeScript | Rust |
| --- | --- |
| arrays.ts | arrays.rs |
| assert.ts | assert.rs |
| buffer.ts | buffer.rs (stream helpers follow with stream.ts) |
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
| lazy.ts | lazy.rs |
| lifecycle.ts | lifecycle.rs |
| linkedList.ts | linked_list.rs |
| map.ts | map.rs |
| marshallingIds.ts | marshalling_ids.rs |
| network.ts | network.rs |
| path.ts | path.rs |
| platform.ts | platform.rs |
| resources.ts | resources.rs |
| sequence.ts | sequence.rs |
| stopwatch.ts | stopwatch.rs |
| strings.ts | strings.rs |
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

## Next files in src/vs/base/common

The full tree has 11754 TypeScript files. The port proceeds file by file, starting with the base
layer and then platform, editor, workbench, code, server and sessions.

- event.ts remainder: EventBufferer, DebounceEmitter, MicrotaskEmitter, leak warning helpers, observable bridges
- observable.ts (the file imports observableInternal, which needs its own folder port)
- Remaining base/common modules, for example async.ts, types.ts, objects.ts, iterator.ts,
  ternarySearchTree.ts, filters.ts, fuzzyScorer.ts, glob.ts, json.ts, color.ts, stream.ts,
  keyCodes.ts, labels.ts, paging.ts, validation.ts, date.ts, htmlContent.ts, ternarySearchTree.ts
