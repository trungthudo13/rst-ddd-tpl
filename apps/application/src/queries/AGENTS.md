# Read Queries

Applies to `apps/application/src/queries/`. Follow the
[application layer rules](../../AGENTS.md).

- Store query models and their handlers here. A query model describes what to
  read from the system and the input needed to select that data.
- Execute read use cases by orchestrating domain objects and coordinating
  injected dependencies. Keep business rules in domain and persistence,
  messaging, caching, and external integration implementations in infrastructure.
- Queries read and return existing system state. They must not create, update,
  or delete data, invoke commands, or trigger actions that change system state.
- Keep each query model and its handler together in one operation file. Handlers
  read through constructor-injected shared ports and expose `execute`.
