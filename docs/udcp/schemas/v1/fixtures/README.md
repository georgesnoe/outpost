# UDCP V1 conformance fixtures

Fixtures are JSON documents consumed by the shared conformance suite.

- `operations/valid/`: each file contains `parameters` and `result` for the operation named by its filename. Validate each half against that operation schema's corresponding `$defs` entry.
- `operations/invalid/`: each file contains `operation`, `parameters`, and `result`. The operation parameters MUST fail validation against the matching schema. The result object is included to make the case self-contained.
- `messages/valid/`: complete UDCP envelopes. Validate each against its message-family schema.

The valid fixtures are representative minimum examples, not exhaustive behavior tests. The conformance suite must additionally test missing required fields, unknown properties, malformed UUIDv7 values, non-UTC timestamps, invalid enums, size limits, and all cross-field/security invariants documented in the protocol.

Invalid cases are intentionally rejected:

- filesystem path traversal outside an authorized root;
- discovery request exceeding the 256-host cap;
- process.close with an empty process list.

Authorization, confirmation, path confinement, process identity, and network scope require semantic tests in addition to JSON Schema validation; JSON Schema alone cannot prove these runtime security properties.
