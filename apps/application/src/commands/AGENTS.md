# State-Changing Commands

Applies to `apps/application/src/commands/`. Follow the
[application layer rules](../../AGENTS.md).

- Store command models and their handlers here. A command describes an intended
  change to system state.
- Commands may return a domain entity, an explicit command result, or no value.
  Returning data does not make a command a read-only use case.
- Keep use cases that only read data in `queries/`. A command may read current
  state when needed to validate or apply its intended change.
- Execute the use case by orchestrating domain objects, coordinating injected
  dependencies, and defining which writes must commit or roll back together.
  Coordinate required transactions through shared ports; infrastructure owns
  the concrete database transaction operations.
- Do not work directly with infrastructure implementations, database clients,
  SQL, or provider SDKs. Access persistence through constructor-injected ports
  declared in shared.
- Always pass through domain constructors, entity methods, or domain services
  for validation and business-rule execution before storing data. Persist only
  after those checks succeed; propagate failures without writing invalid data.
  Keep business rules in domain and orchestration in application.
- Keep each command model and its handler together in one operation file.
  Handlers expose `execute`; representation conversions belong in application
  mappers and must preserve domain validation.
