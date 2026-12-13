# UDCP V1 JSON Schemas

All schemas use JSON Schema Draft 2020-12. The versioned entry point is `index.schema.json`.

## Message families

- `common/`: UUIDv7 identifiers, UTC timestamps, canonical envelope, structured errors.
- `session/messages.schema.json`: hello, welcome, heartbeat, goodbye.
- `device/messages.schema.json`: presence and capability updates.
- `command/messages.schema.json`: command, acknowledgement, command state, result, cancellation.
- `events/messages.schema.json`: asynchronous events and protocol errors.

## Operation contracts

`operations/index.schema.json` selects one of the operation contracts. Each operation schema contains `$defs.parameters` and `$defs.result`; validate the command's `parameters` against the former and the returned `output` against the latter.

There are 19 operation contracts covering Filesystem, Screen/Window, Process, System, and Network. Public operation identifiers are listed in the desktop operations specification.

## Fixtures

- `fixtures/operations/valid/`: one positive parameter/result fixture per operation.
- `fixtures/operations/invalid/`: negative validation cases.
- `fixtures/messages/valid/`: representative valid UDCP message envelopes.
- `fixtures/README.md`: fixture purpose and expected validation outcomes.

Fixtures are normative regression inputs. A validator must accept every valid fixture and reject every invalid fixture.

## Compatibility

Schema identifiers are stable and versioned. Do not modify the meaning of a published V1 field. A breaking contract change requires a new major schema version; backward-compatible optional additions require an explicit minor-version release and updated negotiation policy.
