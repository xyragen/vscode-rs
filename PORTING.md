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
| cancellation.ts | cancellation.rs |
| collections.ts | collections.rs |
| comparers.ts | comparers.rs |
| equals.ts | equals.rs (typed helpers only) |
| errors.ts | errors.rs |
| event.ts | event.rs (core, timers, relay, multiplexer, buffer) |
| functional.ts | functional.rs |
| hash.ts | hash.rs |
| lazy.ts | lazy.rs |
| lifecycle.ts | lifecycle.rs |
| linkedList.ts | linked_list.rs |
| map.ts | map.rs (all containers without URI keys) |
| marshallingIds.ts | marshalling_ids.rs |
| path.ts | path.rs |
| platform.ts | platform.rs |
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

## Next files in src/vs/base/common

- map.ts remainder: ResourceMap, ResourceSet, NKeyMap, DisposableResourceMap
- event.ts remainder: AsyncEmitter, chain, split, toPromise, observable bridges
- equals.ts remainder: structuralEquals, getStructuralKey, jsonStringifyEquals
- The rest of src/vs: platform, editor, workbench, code, server, sessions
